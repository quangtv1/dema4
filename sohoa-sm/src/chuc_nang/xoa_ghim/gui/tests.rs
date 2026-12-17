use super::sua_vung::Muc;
use super::*;
use crate::chuc_nang::xoa_ghim::core::kho::KieuGhi;
use crate::chuc_nang::xoa_ghim::core::thao_tac::{LoaiThaoTac, ThaoTac};
use crate::chuc_nang::xoa_ghim::core::vung::{ApTrang, LoaiVung, ViTri, Vung};
use std::time::Duration;

#[test]
fn vung_chung_va_rieng_luu_kho_mo_lai_thu_muc_thay_lai() {
    let d = std::env::temp_dir().join(format!("dema4_man_xg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let nguon = d.join("Nguon");
    std::fs::create_dir_all(nguon.join("con")).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 2);
    crate::chung::thu_nghiem::tao_pdf(&nguon.join("con/b.pdf"), 1);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(nguon.clone());
    assert_eq!(man.ds.len(), 2);
    assert!(man.bo.tm.vung.is_empty(), "thư mục mới: chưa có vùng nào (góc / cạnh / Tùy biến đều tắt)");
    man.bo.bat_tat(ViTri::CanhTrai, false, &Muc::Chung(ApTrang::TatCa), 0);
    assert!(man.bo.them_ve((0.2, 0.2, 0.3, 0.1), LoaiVung::BaoVe, &Muc::Rieng(vec![1])));
    man.chon_file(1); // đổi file → ghi ngay phần riêng của file trước
    assert!(man.bo.vf.vung.is_empty());
    man.ghi_ngay();
    let mut lai = ManXoaGhim::default();
    lai.mo_thu_muc(nguon.clone());
    assert!(lai.bo.tm.vung.iter().any(|z| z.vi_tri == ViTri::CanhTrai));
    assert_eq!(lai.bo.vf.vung.len(), 1, "vùng riêng trang của a.pdf");
    assert_eq!(lai.bo.vf.vung[0].ap_trang, ApTrang::MotTrang(1));
    // Đổi tên file: vùng riêng theo nội dung vẫn còn
    std::fs::rename(nguon.join("a.pdf"), nguon.join("a_doi_ten.pdf")).unwrap();
    let mut doi_ten = ManXoaGhim::default();
    doi_ten.mo_thu_muc(nguon.clone());
    assert_eq!(doi_ten.bo.vf.vung.len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn goc_mep_theo_pham_vi_vung_ve_theo_trang_chon_vo_doi_chi_khi_ve_xoa() {
    let d = std::env::temp_dir().join(format!("dema4_man_xg_tt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&d.join("a.pdf"), 3);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    // Góc dưới phải bật khi đang chọn Trang lẻ → vùng chung áp trang lẻ
    man.loc_trang = LocTrang::Le;
    man.bat_tat_co_san(ViTri::GocDuoiPhai);
    let z = man.bo.tm.vung.iter().find(|z| z.vi_tri == ViTri::GocDuoiPhai).unwrap();
    assert_eq!(z.ap_trang, ApTrang::Le);
    assert_eq!(man.bo.chon.iter().map(|c| c.0).collect::<Vec<_>>(), vec![false], "góc vừa bật được chọn");
    // Bấm lại → tắt
    man.bat_tat_co_san(ViTri::GocDuoiPhai);
    assert!(!man.bo.tm.vung.iter().any(|z| z.vi_tri == ViTri::GocDuoiPhai));
    // "−" + Trang chọn (trang 3 đang chọn) → vùng riêng của file, chỉ trang đó
    man.ve = Some(LoaiVung::Xoa);
    man.loc_trang = LocTrang::TrangChon;
    man.them_ve((0.1, 0.1, 0.2, 0.2), 2);
    assert_eq!((man.bo.vf.vung[0].loai, man.bo.vf.vung[0].ap_trang), (LoaiVung::Xoa, ApTrang::MotTrang(2)));
    // "−" + Vô đối → vùng vô đối riêng trang
    man.loc_trang = LocTrang::VoDoi;
    man.them_ve((0.5, 0.5, 0.2, 0.2), 1);
    assert_eq!((man.bo.vf.vung[1].loai, man.bo.vf.vung[1].ap_trang), (LoaiVung::VoDoi, ApTrang::MotTrang(1)));
    // "+" + Mọi trang → vùng bảo vệ chung thư mục (áp mọi file đã tick)
    man.ve = Some(LoaiVung::BaoVe);
    man.loc_trang = LocTrang::TatCa;
    man.them_ve((0.3, 0.3, 0.1, 0.1), 0);
    assert_eq!(man.bo.vf.vung.len(), 2);
    let chung = man.bo.tm.vung.last().unwrap();
    assert_eq!((chung.loai, chung.ap_trang, chung.vi_tri), (LoaiVung::BaoVe, ApTrang::TatCa, ViTri::Tay), "Mọi trang → vùng chung");
    // Bỏ chọn file → không chạy file đó
    man.chon_chay[0] = false;
    assert!(man.can_chay().is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

/// Chụp ảnh tài liệu màn Xóa ghim (thư mục PDF mẫu trung tính, không dữ liệu thật):
/// `DEMA4_MAU_XG=<thư mục> DEMA4_ANH=<thư mục ảnh> cargo test --release chup_man_xoa_ghim -- --ignored`
/// → `xoa-ghim-trong.png` (chưa mở), `xoa-ghim.png` (màn chính, đang chọn vùng cạnh trái), `xoa-ghim-cau-hinh.png`
/// (Cấu hình › Xóa ghim), `xoa-ghim-xong.png` (hộp kết quả sau khi chạy).
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_man_xoa_ghim() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    let anh = PathBuf::from(anh);
    let rong: f32 = std::env::var("DEMA4_RONG").ok().and_then(|v| v.parse().ok()).unwrap_or(1440.0);
    let cao: f32 = std::env::var("DEMA4_CAO").ok().and_then(|v| v.parse().ok()).unwrap_or(860.0);
    let mut man = ManXoaGhim::default();
    man.license = crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10)));
    // Màn trống (chưa mở thư mục)
    {
        let mut trong = ManXoaGhim::default();
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_pixels_per_point(1.25).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            trong.ve(ui, &mut CauHinhXoaGhim::default());
        });
        h.run_steps(3);
        h.render().unwrap().save(anh.join("xoa-ghim-trong.png")).unwrap();
    }
    man.mo_thu_muc(PathBuf::from(mau));
    if !man.bo.tm.vung.iter().any(|z| z.vi_tri == ViTri::CanhTrai) {
        man.bo.bat_tat(ViTri::CanhTrai, false, &Muc::Chung(ApTrang::TatCa), 0);
    }
    man.bo.chon = man.bo.tm.vung.iter().position(|z| z.vi_tri == ViTri::CanhTrai).map(|i| (false, i)).into_iter().collect();
    man.bo.them_ve((0.62, 0.035, 0.3, 0.05), LoaiVung::BaoVe, &Muc::Rieng(vec![0]));
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let hop: std::rc::Rc<std::cell::RefCell<Option<crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh>>> = Default::default();
    let hop2 = hop.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_pixels_per_point(1.25).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
        if let Some(h) = hop2.borrow_mut().as_mut() {
            h.cua_so_nho = true;
            let _ = h.ve_cua_so(ui.ctx());
        }
    });
    let cho = |h: &mut egui_kittest::Harness, n: usize| {
        for _ in 0..n {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    cho(&mut h, 80);
    h.render().unwrap().save(anh.join("xoa-ghim.png")).unwrap();
    // Cấu hình › Xóa ghim trên nền màn đang mở
    {
        let mut x = crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&crate::chung::cau_hinh::CauHinh::default(), crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::XoaGhim);
        x.xg.thu_muc = man.borrow().cau_hinh_thu_muc();
        *hop.borrow_mut() = Some(x);
        cho(&mut h, 20);
        h.render().unwrap().save(anh.join("xoa-ghim-cau-hinh.png")).unwrap();
        *hop.borrow_mut() = None;
        cho(&mut h, 5);
    }
    man.borrow_mut().bam_chay(true);
    cho(&mut h, 80);
    h.render().unwrap().save(anh.join("xoa-ghim-xong.png")).unwrap();
}

/// Màn Xóa ghim chưa bật bút lông, phạm vi Mọi trang: để thử chọn / vẽ vùng, phím, thao tác theo phạm vi.
/// Mặc định thật của màn (bút bật sẵn, Trang chọn) kiểm ở `mo_xoa_ghim_bat_san_but_long_pham_vi_trang_chon`.
fn man_khong_but() -> ManXoaGhim {
    let mut man = ManXoaGhim::default();
    man.but.bat = false;
    man.loc_trang = LocTrang::TatCa;
    man.pham_vi_nho[0] = LocTrang::TatCa;
    man
}

#[test]
fn mo_xoa_ghim_bat_san_but_long_pham_vi_trang_chon() {
    use egui_kittest::kittest::Queryable;
    let d = thu_muc_mau("mac_dinh_but", &[("a.pdf", 3)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    cho_so_trang(&man, &mut h, 3);
    assert!(man.borrow().but.bat, "mở Xóa ghim: bút lông bật sẵn");
    assert_eq!(man.borrow().loc_trang, LocTrang::TrangChon);
    h.get_by_label("Đầu bút");
    // Esc thôi bút (chưa vẽ gì); phạm vi giữ nguyên, thanh độ to / đầu bút ẩn
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!man.borrow().but.bat);
    assert!(h.query_by_label("Đầu bút").is_none());
    assert_eq!(man.borrow().loc_trang, LocTrang::TrangChon);
    // Mọi trang rồi bật bút (P) → tự chuyển Trang chọn
    h.get_by_label("Mọi trang").click();
    h.run_steps(2);
    assert_eq!(man.borrow().loc_trang, LocTrang::TatCa);
    h.key_press(egui::Key::P);
    h.run_steps(2);
    assert!(man.borrow().but.bat);
    assert_eq!(man.borrow().loc_trang, LocTrang::TrangChon);
    let _ = std::fs::remove_dir_all(&d);
}

/// Thư mục tạm có `ten` PDF (số trang theo danh sách).
fn thu_muc_mau(ten: &str, ds: &[(&str, usize)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_man_xg_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for (f, n) in ds {
        let p = d.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&p, *n);
        // Kho nhãn là một kho dùng chung cho cả tiến trình test, khoá theo nội dung PDF: các mẫu giống hệt nhau sẽ
        // chia sẻ nhãn giữa các test. Thêm một dòng chú thích riêng cho từng file để mỗi file mẫu có id riêng.
        let mut bytes = std::fs::read(&p).unwrap();
        bytes.extend_from_slice(format!("\n%{ten}/{f}\n").as_bytes());
        std::fs::write(&p, bytes).unwrap();
    }
    d
}

/// Bấm Thực hiện rồi đợi kiểm trang Nghi ở nền xong (không có khung hình nào để nhận kết quả).
fn bam_chay_cho(man: &mut ManXoaGhim, tat_ca: bool) {
    man.bam_chay_voi(tat_ca, &Default::default());
    let ctx = egui::Context::default();
    let het_han = std::time::Instant::now() + Duration::from_secs(10);
    while man.cho_nghi.is_some() && std::time::Instant::now() < het_han {
        std::thread::sleep(Duration::from_millis(10));
        man.nhan_kiem_nghi(&ctx);
    }
    assert!(man.cho_nghi.is_none(), "kiểm trang Nghi phải xong");
}

/// Như `bam_chay_cho` khi màn đang chạy trong khung thử: chạy khung hình tới khi hộp mở.
fn bam_chay_cho_khung(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, h: &mut egui_kittest::Harness<'static>, tat_ca: bool) {
    man.borrow_mut().bam_chay_voi(tat_ca, &Default::default());
    for _ in 0..600 {
        if man.borrow().cho_nghi.is_none() {
            break;
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(man.borrow().cho_nghi.is_none(), "kiểm trang Nghi phải xong");
}

/// Chờ luồng nền đọc xong số trang.
fn cho_thong_tin(man: &mut ManXoaGhim) {
    for _ in 0..200 {
        if let Some(n) = &man.nhan_thong_tin {
            for (i, tt) in n.try_iter() {
                man.thong_tin[i] = Some(tt);
            }
        }
        if man.thong_tin.iter().all(Option::is_some) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("không đọc xong số trang");
}

#[test]
fn loc_so_trang_va_nang_cao() {
    let f = khop_so("1-3, 7, >10, <=0").unwrap();
    assert!(f(2) && f(7) && f(11) && f(0) && !f(5) && !f(10));
    assert!(khop_so("  ").is_none() && khop_so("abc").is_none());
    // Cỡ trang theo điểm PDF như màn Đếm: A4 dọc, A3 ngang, A4 dọc
    let tt = ThongTinFile { so_trang: 3, trang: vec![(595.276, 841.89), (1190.551, 841.89), (595.276, 841.89)] };
    let qt = crate::chung::pdf::dem::QuyTac::default();
    let khop = |tt: &ThongTinFile, l: &LocNangCao| khop_nang_cao(tt, l, &qt);
    let mut l = LocNangCao::default();
    assert!(khop(&tt, &l), "mặc định A3 + A4, 2 chiều");
    l.kho = [false; 8];
    l.kho[3] = true;
    l.ngang = false;
    assert!(!khop(&tt, &l), "A3 chỉ có trang ngang");
    l.ngang = true;
    l.dai = "1, 3".into();
    assert!(!khop(&tt, &l), "A3 ngang ở trang 2 — ngoài dải");
    l.dai = "2".into();
    assert!(khop(&tt, &l));
    // Ô có mặt: chỉ A3, A4; có cả ngang lẫn dọc. File chỉ A4 dọc → không có ngang
    let (kho, ngang, doc) = co_mat(&[Some(tt.clone()), None], &qt);
    assert_eq!((kho, ngang, doc), ([false, false, false, true, true, false, false, false], true, true));
    let chi_doc = ThongTinFile { so_trang: 1, trang: vec![(595.276, 841.89)] };
    assert_eq!(co_mat(&[Some(chi_doc)], &qt).1, false);
    // Ranh giới khổ tuỳ chỉnh của Đếm: A4 dài 297 mm, đặt ranh A3|A4 = 290 mm → xếp A3
    let mut rg = [0.0; 7];
    for (i, r) in rg.iter_mut().enumerate() {
        *r = [1000.0, 700.0, 500.0, 290.0, 250.0, 180.0, 120.0][i];
    }
    let qt2 = crate::chung::pdf::dem::QuyTac { ranh_gioi_mm: Some(rg), ..Default::default() };
    assert!(co_mat(&[Some(tt)], &qt2).0[3] && !co_mat(&[Some(ThongTinFile { so_trang: 1, trang: vec![(595.276, 841.89)] })], &qt2).0[4]);
}

#[test]
fn danh_sach_sap_xep_loc_ten_va_so_trang() {
    let d = thu_muc_mau("ds", &[("b10.pdf", 1), ("a2.pdf", 3), ("con/a10.pdf", 2)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    cho_thong_tin(&mut man);
    let ten = |m: &ManXoaGhim| m.thu_tu_hien().iter().map(|&i| m.ds[i].0.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
    // Tên tự nhiên (đường dẫn tương đối): a2 < b10 < con/a10
    assert_eq!(ten(&man), ["a2.pdf", "b10.pdf", "a10.pdf"]);
    man.sap_giam = true;
    assert_eq!(ten(&man), ["a10.pdf", "b10.pdf", "a2.pdf"]);
    man.sap_theo = SapTheo::Trang;
    man.sap_giam = false;
    assert_eq!(ten(&man), ["b10.pdf", "a10.pdf", "a2.pdf"], "1 < 2 < 3 trang");
    man.loc_so = ">1".into();
    assert_eq!(ten(&man), ["a10.pdf", "a2.pdf"]);
    man.loc_so.clear();
    man.loc_ten = "A1".into();
    assert_eq!(ten(&man), ["a10.pdf"], "không phân biệt hoa thường, theo đường dẫn trong thư mục con");
    man.loc_ten = "10".into();
    assert_eq!(ten(&man), ["b10.pdf", "a10.pdf"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn chon_nhieu_xoa_vung_ve_can_xac_nhan_va_hoan_tac() {
    let d = thu_muc_mau("xoa", &[("a.pdf", 2)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    man.loc_trang = LocTrang::TatCa;
    man.bat_tat_co_san(ViTri::GocTrenTrai);
    man.ve = Some(LoaiVung::Xoa);
    man.them_ve((0.1, 0.1, 0.2, 0.2), 0);
    man.them_ve((0.5, 0.5, 0.2, 0.2), 0);
    man.ve = None;
    assert_eq!(man.bo.moi_vung_ve_cua(CongCu::XoaGhim).len(), 2);
    // Ctrl+A chọn cả góc lẫn vùng vẽ; xoá chỉ lấy vùng vẽ
    man.bo.chon = man.bo.tat_ca();
    let ve = man.bo.chi_vung_ve(&man.bo.chon.clone());
    assert_eq!(ve.len(), 2);
    // Nút "Xóa vùng vẽ" mở hộp xác nhận, chưa xoá
    man.xac_nhan_xoa = Some(man.bo.moi_vung_ve_cua(CongCu::XoaGhim));
    assert_eq!(man.bo.moi_vung_ve_cua(CongCu::XoaGhim).len(), 2);
    assert_eq!(man.bo.xoa(&man.xac_nhan_xoa.take().unwrap()), 2);
    assert!(man.bo.moi_vung_ve_cua(CongCu::XoaGhim).is_empty());
    assert_eq!(man.bo.tm.vung.len(), 1, "góc giữ nguyên");
    assert!(man.bo.hoan_tac());
    assert_eq!(man.bo.moi_vung_ve_cua(CongCu::XoaGhim).len(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn file_dich_theo_kieu_ghi_va_mot_file() {
    let d = thu_muc_mau("dich", &[("a.pdf", 1), ("con/b.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    assert_eq!(man.ds.len(), 2);
    let ra = man.thu_muc_ket_qua_hien_tai().unwrap();
    assert!(ra.to_string_lossy().ends_with("_xoaghim"), "mặc định: nhân bản cạnh nguồn");
    assert!(man.ds.iter().all(|(_, dich)| dich.starts_with(&ra)));
    // Cạnh file gốc: đích = <tên>_xoaghim.pdf cùng thư mục; danh sách không lẫn file kết quả
    man.bo.tm.ghi.kieu = KieuGhi::CanhFile;
    man.lap_ds_giu_chon();
    assert!(man.ds.iter().all(|(n, dich)| dich.parent() == n.parent() && dich.file_name().unwrap().to_string_lossy().ends_with("_xoaghim.pdf")));
    std::fs::copy(d.join("a.pdf"), d.join("a_xoaghim.pdf")).unwrap();
    man.lap_ds_giu_chon();
    assert_eq!(man.ds.len(), 2, "bỏ *_xoaghim.pdf");
    // Ghi đè: đích = nguồn
    man.bo.tm.ghi.ghi_de = true;
    man.lap_ds_giu_chon();
    assert!(man.ds.iter().all(|(n, dich)| n == dich));
    // Mở đúng 1 file
    let mut mot = ManXoaGhim::default();
    mot.mo_pdf(d.join("con/b.pdf"));
    assert_eq!(mot.ds.len(), 1);
    assert_eq!(mot.thu_muc.as_deref(), Some(d.join("con").as_path()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn chia_doi_thanh_cong_cu_va_cau_hinh_chung_dong_bo() {
    let d = thu_muc_mau("cfg", &[("a.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    assert_eq!(man.rong_nho(), 0.0, "chưa mở: không có cột trang thu nhỏ");
    man.mo_thu_muc(d.clone());
    assert!(man.rong_nho() > 0.0);
    man.cfg.thu_nho = false;
    assert_eq!(man.rong_nho(), 0.0);
    // Cấu hình theo thư mục qua hộp Cấu hình
    let mut c = man.cau_hinh_thu_muc().unwrap();
    c.xuat.dpi = 200;
    c.tc.nen_trang = true;
    man.ap_cau_hinh_thu_muc(c);
    assert_eq!((man.bo.tm.xuat.dpi, man.bo.tm.tuy_chon.nen_trang), (200, true));
    let mut lai = ManXoaGhim::default();
    lai.mo_thu_muc(d.clone());
    assert_eq!(lai.bo.tm.xuat.dpi, 200, "lưu kho theo thư mục");
    // Chưa có mô hình: tick Nhận diện layout không bật được ở thanh công cụ (ô mờ) — cờ lưu vẫn tắt mặc định
    assert!(!lai.bo.tm.tuy_chon.nhan_dien);
    let _ = std::fs::remove_dir_all(&d);
}

/// Ảnh đối chiếu prototype (dữ liệu mẫu trung tính):
/// `DEMA4_MAU_XG=<thư mục> DEMA4_ANH=<thư mục ảnh> cargo test --release chup_doi_chieu_prototype -- --ignored`
/// → `doi-chieu-trong.png`, `doi-chieu-mo.png`, `doi-chieu-cau-hinh.png` (1600 × 900, như ảnh prototype).
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_doi_chieu_prototype() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    let anh = PathBuf::from(anh);
    let chup = |ten: &str, man: ManXoaGhim, cau_hinh: bool| {
        let man = std::rc::Rc::new(std::cell::RefCell::new(man));
        let m2 = man.clone();
        let mut da_cai = false;
        let mut hop = cau_hinh.then(|| {
            let mut h = crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&crate::chung::cau_hinh::CauHinh::default(), crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::XoaGhim);
            h.xg.thu_muc = man.borrow().cau_hinh_thu_muc();
            h
        });
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
            if let Some(hop) = &mut hop {
                hop.cua_so_nho = true;
                let _ = hop.ve_cua_so(ui.ctx());
            }
        });
        for _ in 0..90 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(anh.join(ten)).unwrap();
    };
    chup("doi-chieu-trong.png", ManXoaGhim::default(), false);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(PathBuf::from(&mau));
    man.bo.chon = vec![(false, 0)];
    chup("doi-chieu-mo.png", man, false);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(PathBuf::from(&mau));
    chup("doi-chieu-cau-hinh.png", man, true);
}

/// Dựng màn trong khung kittest `rong × cao`; trả (màn dùng chung, khung thử).
fn khung_thu(man: ManXoaGhim, rong: f32, cao: f32) -> (std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, egui_kittest::Harness<'static>) {
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    (man, h)
}

/// Chờ luồng nền báo xong số trang của file đang xem (`n` trang).
fn cho_so_trang(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, h: &mut egui_kittest::Harness<'static>, n: usize) {
    for _ in 0..300 {
        h.run_steps(1);
        if man.borrow().kho_trang.len() == n {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("không đọc xong số trang ({} ≠ {n})", man.borrow().kho_trang.len());
}

/// Giữ phím phụ `phu` suốt lúc `f` chạy (kittest chỉ giữ phím phụ qua các khung hình khi đặt riêng).
fn voi_phim_phu(h: &mut egui_kittest::Harness<'static>, phu: egui::Modifiers, f: impl FnOnce(&mut egui_kittest::Harness<'static>)) {
    h.event(egui::Event::ModifiersChanged(phu));
    h.run_steps(1);
    f(h);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::default()));
    h.run_steps(1);
}

/// Thanh công cụ là 1 hàng: đủ nút, Hoàn tác / Cấu hình ở mép phải, mọi nút cùng 1 dải dọc và nút cuối của nhóm trái
/// (Xóa vùng vẽ) không bị nhóm phải che ở các bề rộng của bốn chế độ hiện (≥ 1840, 1550–1839, 1346–1549, ≤ 1345).
#[test]
fn thanh_cong_cu_mot_hang_o_moi_be_rong() {
    use egui_kittest::kittest::Queryable;
    let mut loi: Vec<String> = Vec::new();
    for rong in [1920.0, 1840.0, 1839.0, 1700.0, 1550.0, 1549.0, 1400.0, 1346.0, 1345.0] {
        let d = thu_muc_mau("mot_hang", &[("a.pdf", 2)]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        let (_man, mut h) = khung_thu(man, rong, 760.0);
        h.run_steps(3);
        let cao_hang = if rong >= 1840.0 { 64.0 } else { 52.0 };
        let hoan_tac = h.get_by_label("Hoàn tác").rect();
        let cau_hinh = h.get_by_label("Cấu hình Xóa ghim").rect();
        assert!(hoan_tac.max.x <= cau_hinh.min.x + 1.0 && cau_hinh.max.x <= rong, "{rong}: Hoàn tác / Cấu hình nằm mép phải");
        let cuoi = h.get_by_label("Scan hướng").rect();
        if cuoi.max.x > hoan_tac.min.x {
            loi.push(format!("{rong}: nút cuối nhóm trái ({cuoi:?}) bị nhóm phải ({hoan_tac:?}) che — hàng quá dài"));
        }
        for ten in ["Xóa ghim", "Crop", "Góc trên trái", "Mép trái", "Vẽ vùng xoá", "Vẽ vùng bảo vệ", "Mọi trang", "Trang lẻ", "Trang chẵn", "Trang chọn", "Nhận diện layout", "Nền trắng", "Trái 90°", "Phải 90°", "Nghiêng", "Nghiêng (số)", "Nghiêng về 0°", "Xóa vùng vẽ", "Scan hướng"] {
            let r = h.get_by_label(ten).rect();
            // Mọi nút nằm trong dải dọc của hàng; nút 1 dòng cùng tâm với Cấu hình (nút xếp 2 dòng chỉ cần trong hàng)
            let hai_dong = ["Xóa ghim", "Crop", "Mọi trang", "Trang lẻ", "Trang chẵn", "Trang chọn"].contains(&ten);
            let nua = cao_hang / 2.0 + 1.0;
            if !(r.top() >= cau_hinh.center().y - nua && r.bottom() <= cau_hinh.center().y + nua) {
                loi.push(format!("{rong}: nút '{ten}' ({r:?}) ngoài hàng quanh Cấu hình ({cau_hinh:?})"));
            }
            let nhom_nghieng = rong >= 1840.0 && ["Nghiêng", "Nghiêng (số)", "Nghiêng về 0°"].contains(&ten);
            if !(hai_dong || nhom_nghieng || (r.center().y - cau_hinh.center().y).abs() <= 6.0) {
                loi.push(format!("{rong}: nút '{ten}' ({r:?}) không cùng tâm với Cấu hình ({cau_hinh:?})"));
            }
            if r.max.x > hoan_tac.min.x {
                loi.push(format!("{rong}: nút '{ten}' nằm sau nhóm phải, quá {} điểm", r.max.x - hoan_tac.min.x));
            }
        }
        // Các nút đã gỡ khỏi thanh
        for ten in ["Đầu vào", "Kiểu ghi", "File đích", "Ghi ra"] {
            assert!(h.query_by_label(ten).is_none(), "{rong}: '{ten}' đã chuyển khỏi màn chính");
        }
        if let Some(dd) = std::env::var_os("DEMA4_ANH") {
            if let Ok(anh) = h.render() {
                let _ = anh.save(PathBuf::from(dd).join(format!("xoa-ghim-thanh-{rong}.png")));
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
    assert!(loi.is_empty(), "{loi:#?}");
}

/// Bấm ô "Nền trắng" ở thanh công cụ → đổi tuỳ chọn thư mục (bật / tắt), ảnh Đích làm lại (mã cấu hình đổi).
#[test]
fn o_to_nen_trang_bat_tat_duoc() {
    use egui_kittest::kittest::Queryable;
    let d = thu_muc_mau("nen", &[("a.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    h.run_steps(3);
    let truoc = man.borrow().bo.tm.tuy_chon.nen_trang;
    let ma_truoc = man.borrow().cau_hinh_xem().1;
    h.get_by_label("Nền trắng").click();
    h.run_steps(2);
    assert_eq!(man.borrow().bo.tm.tuy_chon.nen_trang, !truoc, "bấm 1 lần → đổi");
    assert_ne!(man.borrow().cau_hinh_xem().1, ma_truoc, "ảnh Đích phải làm lại");
    h.get_by_label("Nền trắng").click();
    h.run_steps(2);
    assert_eq!(man.borrow().bo.tm.tuy_chon.nen_trang, truoc, "bấm lần 2 → về như cũ");
    let _ = std::fs::remove_dir_all(&d);
}

/// Thu gọn (^) → hàng mini: bấm góc / mép bật-tắt vùng, − / + vẽ vùng, phạm vi trang đổi vùng đang chọn, xoay,
/// Xóa vùng vẽ hỏi lại; Tab đổi công cụ; bấm ^ lần nữa về thanh đầy đủ.
#[test]
fn thanh_mini_du_chuc_nang() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let d = thu_muc_mau("mini", &[("a.pdf", 2)]);
    let mut man = man_khong_but();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        let mut m = m2.borrow_mut();
        egui::Panel::top("menu").show(ui, |ui| m.nut_thu_gon_cong_cu(ui));
        m.ve(ui, &mut CauHinhXoaGhim::default());
    });
    h.run_steps(3);
    assert!(h.query_by_label("Nghiêng").is_some(), "thanh đầy đủ có thanh nghiêng");
    h.get_by_label("Thu gọn / mở thanh công cụ").click();
    h.run_steps(2);
    assert!(man.borrow().an_cong_cu);
    assert!(h.query_by_label("Nghiêng").is_none(), "thanh đầy đủ đã ẩn");
    assert!(h.get_by_label("Xóa vùng vẽ").accesskit_node().is_disabled(), "chưa có vùng nào: mờ");
    // Góc dưới phải: bật rồi tắt
    h.get_by_label("Góc dưới phải").click();
    h.run_steps(2);
    assert!(man.borrow().bo.tm.vung.iter().any(|z| z.vi_tri == ViTri::GocDuoiPhai));
    // Mép trái bật; phạm vi "Trang lẻ" áp cho vùng vừa bật (đang chọn)
    h.get_by_label("Mép trái").click();
    h.run_steps(2);
    h.get_by_label("Trang lẻ").click();
    h.run_steps(2);
    let z = man.borrow().bo.tm.vung.iter().find(|z| z.vi_tri == ViTri::CanhTrai).cloned().unwrap();
    assert_eq!(z.ap_trang, ApTrang::Le);
    h.get_by_label("Góc dưới phải").click();
    h.run_steps(2);
    assert!(!man.borrow().bo.tm.vung.iter().any(|z| z.vi_tri == ViTri::GocDuoiPhai));
    // − vẽ vùng xoá → có thêm "Vô đối"; bấm lại thôi vẽ
    h.get_by_label("Vẽ vùng xoá").click();
    h.run_steps(2);
    assert_eq!(man.borrow().ve, Some(LoaiVung::Xoa));
    h.get_by_label("Vô đối");
    h.get_by_label("Vẽ vùng bảo vệ").click();
    h.run_steps(2);
    assert_eq!(man.borrow().ve, Some(LoaiVung::BaoVe));
    // Xóa vùng vẽ gồm cả góc / mép đã bật (Mép trái, Trang lẻ) → đang sáng; có vùng vẽ → mở hộp hỏi
    assert!(!h.get_by_label("Xóa vùng vẽ").accesskit_node().is_disabled());
    man.borrow_mut().loc_trang = LocTrang::TatCa;
    man.borrow_mut().them_ve((0.4, 0.4, 0.1, 0.1), 0);
    man.borrow_mut().ve = None;
    h.run_steps(2);
    h.get_by_label("Xóa vùng vẽ").click();
    h.run_steps(2);
    assert!(man.borrow().xac_nhan_xoa.is_some());
    man.borrow_mut().xac_nhan_xoa = None;
    h.run_steps(1);
    // Xoay phải theo phạm vi hiện tại (đang chọn vùng vẽ Mọi trang → mức chung Mọi trang)
    h.get_by_label("Phải 90°").click();
    h.run_steps(2);
    assert_eq!(man.borrow().bo.tm.thao_tac.len(), 1, "xoay theo mức Mọi trang → 1 mục chung");
    // Công cụ Crop: mép trái bật là dải cắt, không phải vùng xoá
    h.get_by_label("Crop").click();
    h.run_steps(2);
    assert_eq!(man.borrow().cong_cu, CongCu::Crop);
    h.get_by_label("Khung giữ");
    if let Some(dd) = std::env::var_os("DEMA4_ANH") {
        if let Ok(anh) = h.render() {
            let _ = anh.save(PathBuf::from(dd).join("xoa-ghim-mini.png"));
        }
    }
    // ^ lần nữa → thanh đầy đủ
    h.get_by_label("Thu gọn / mở thanh công cụ").click();
    h.run_steps(2);
    assert!(!man.borrow().an_cong_cu);
    h.get_by_label("Nghiêng");
    let _ = std::fs::remove_dir_all(&d);
}

/// Vừa bề ngang theo trang đang xem: file trộn A4 dọc + A3 ngang → sang trang A3 thì tỉ lệ nhỏ lại theo trang đó.
#[test]
fn vua_ngang_theo_trang_dang_xem() {
    let d = thu_muc_mau("vua", &[("a.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    // Khổ giả: trang 1 A4 dọc, trang 2 A3 ngang (rộng gấp ~2)
    man.borrow_mut().kho_trang = vec![(595.0, 842.0), (1191.0, 842.0)];
    man.borrow_mut().cfg.tung_trang = true;
    h.run_steps(2);
    let ty_a4 = man.borrow().ty_le_cuoi;
    man.borrow_mut().sang_trang(1);
    h.run_steps(2);
    let ty_a3 = man.borrow().ty_le_cuoi;
    assert!((ty_a4 / ty_a3 - 1191.0 / 595.0).abs() < 0.01, "A4 {ty_a4} vs A3 {ty_a3}: tỉ lệ theo bề rộng trang đang xem");
    let _ = std::fs::remove_dir_all(&d);
}

/// Phóng to quá bề ngang khung: trục giữa khung xem trùng trục giữa trang (cuộn ngang ra giữa, không dính mép trái).
#[test]
fn phong_to_giu_truc_giua_trang() {
    let d = thu_muc_mau("phong", &[("a.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    man.borrow_mut().kho_trang = vec![(595.0, 842.0)];
    h.run_steps(3);
    assert_eq!(man.borrow().cuon_goc.x, 0.0, "vừa ngang: không cuộn ngang");
    man.borrow_mut().ty_le = TyLe::CoDinh(4.0);
    h.run_steps(3);
    // Tâm khung xem = tâm trang (nội dung rộng 595 × 4 + lề, trang cân giữa nội dung)
    let kiem = |m: &ManXoaGhim, khi: &str| {
        let noi = 595.0 * 4.0 + thiet_ke::LE_VUA;
        let muon = (noi - m.rong_xem_cu) / 2.0;
        assert!((m.cuon_goc.x - muon).abs() < 1.0, "{khi}: Gốc cuộn {} ≠ {muon}", m.cuon_goc.x);
        assert!((m.cuon_dich.x - muon).abs() < 1.0, "{khi}: Đích cùng tâm ({})", m.cuon_dich.x);
    };
    kiem(&man.borrow(), "phóng 400%");
    // Ẩn Danh sách → khung rộng ra, vẫn neo giữa
    let rong = man.borrow().rong_xem_cu;
    man.borrow_mut().ds_mo = Some(false);
    h.run_steps(4);
    assert!(man.borrow().rong_xem_cu > rong, "khung xem rộng ra khi ẩn Danh sách");
    kiem(&man.borrow(), "ẩn Danh sách");
    man.borrow_mut().ds_mo = Some(true);
    h.run_steps(4);
    kiem(&man.borrow(), "hiện lại Danh sách");
    // Thu nhỏ lại 250%
    man.borrow_mut().ty_le = TyLe::CoDinh(2.5);
    h.run_steps(4);
    let m = man.borrow();
    let muon = ((595.0 * 2.5 + thiet_ke::LE_VUA) - m.rong_xem_cu) / 2.0;
    assert!((m.cuon_goc.x - muon.max(0.0)).abs() < 1.0, "250%: {} ≠ {muon}", m.cuon_goc.x);
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

/// Lọc nâng cao nằm đáy cột Danh sách: mở thì nở lên trên, thu thì về lại 1 hàng ở đáy (không kẹt giữa cột).
#[test]
fn loc_nang_cao_mo_thu_o_day_cot() {
    let d = thu_muc_mau("locnc", &[("a.pdf", 1), ("b.pdf", 2)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    man.borrow_mut().loc_nc.mo = false;
    h.run_steps(4);
    let thu = man.borrow().loc_nc.cao;
    assert!(thu < 40.0, "thu gọn: 1 hàng ({thu})");
    man.borrow_mut().loc_nc.mo = true;
    h.run_steps(4);
    let mo = man.borrow().loc_nc.cao;
    assert!(mo > 120.0, "mở: đủ cao chứa các hàng lọc ({mo})");
    man.borrow_mut().loc_nc.mo = false;
    h.run_steps(4);
    assert_eq!(man.borrow().loc_nc.cao, thu, "thu lại: về đúng 1 hàng ở đáy");
    let _ = std::fs::remove_dir_all(&d);
}

/// Lọc nâng cao: mặc định thu gọn; đổi điều kiện chưa lọc, bấm Áp dụng mới lọc; tắt ô bật / tắt thì thôi lọc nhưng giữ
/// điều kiện; Bỏ lọc xoá điều kiện đã áp.
#[test]
fn loc_nang_cao_ap_dung_bat_tat_va_bo_loc() {
    use egui_kittest::kittest::Queryable;
    let d = thu_muc_mau("apdung", &[("a.pdf", 1), ("b.pdf", 3)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    assert!(!man.loc_nc.mo, "mặc định thu gọn");
    man.loc_nc.mo = true;
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    for _ in 0..200 {
        h.run_steps(1);
        if man.borrow().thong_tin.iter().all(Option::is_some) && !man.borrow().thong_tin.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(2);
    let hien = |m: &ManXoaGhim| m.thu_tu_hien().len();
    assert!(man.borrow().loc_nc.ap.is_none(), "mặc định chọn hết = không lọc");
    assert!(h.query_by_label("Bỏ lọc").is_none(), "chưa áp: không có Bỏ lọc");
    // Gõ dải trang: chưa lọc tới khi bấm Áp dụng
    h.get_by_label("Trong dải trang").click();
    h.run_steps(1);
    h.get_by_label("Trong dải trang").type_text("2-3");
    h.run_steps(2);
    assert!(man.borrow().loc_nc.ap.is_none(), "đang gõ: chưa áp");
    h.get_by_label("Áp dụng").click();
    h.run_steps(2);
    assert_eq!(man.borrow().loc_nc.ap.as_ref().map(|l| l.dai.as_str()), Some("2-3"), "Áp dụng: áp dải trang");
    assert_eq!(hien(&man.borrow()), 1, "chỉ còn file có trang 2-3");
    // Tắt ô bật / tắt: hiện lại mọi file, điều kiện vẫn giữ
    h.get_by_label("Bật / tắt lọc nâng cao").click();
    h.run_steps(2);
    assert_eq!(hien(&man.borrow()), 2, "tắt lọc nâng cao: hiện mọi file");
    assert!(man.borrow().loc_nc.ap.is_some(), "tắt: giữ điều kiện đã áp");
    h.get_by_label("Bật / tắt lọc nâng cao").click();
    h.run_steps(2);
    assert_eq!(hien(&man.borrow()), 1, "bật lại: lọc tiếp");
    h.get_by_label("Bỏ lọc").click();
    h.run_steps(2);
    assert!(man.borrow().loc_nc.ap.is_none(), "Bỏ lọc: thôi áp");
    assert_eq!(hien(&man.borrow()), 2);
    let _ = std::fs::remove_dir_all(&d);
}

/// Phóng / thu nhiều bước liên tiếp rồi về tỉ lệ cũ: khung xem quay lại đúng chỗ (không trôi dọc, ngang).
#[test]
fn phong_thu_lien_tuc_khong_troi() {
    let d = thu_muc_mau("troi", &[("a.pdf", 5)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    man.borrow_mut().kho_trang = vec![(595.0, 842.0); 5];
    man.borrow_mut().ty_le = TyLe::CoDinh(0.8);
    h.run_steps(4);
    man.borrow_mut().cuon_toi = Some(2);
    h.run_steps(4);
    let dau = man.borrow().cuon_goc;
    assert!(dau.y > 100.0, "đã cuộn tới trang 3: {dau:?}");
    // Mỗi khung hình 1 bước như Ctrl + cuộn chuột
    for i in 1..=10 {
        man.borrow_mut().ty_le = TyLe::CoDinh(0.8 + 0.1 * i as f32);
        h.run_steps(1);
    }
    for i in (0..10).rev() {
        man.borrow_mut().ty_le = TyLe::CoDinh(0.8 + 0.1 * i as f32);
        h.run_steps(1);
    }
    h.run_steps(5);
    let cuoi = man.borrow().cuon_goc;
    assert!((cuoi.y - dau.y).abs() < 2.0, "dọc trôi: {dau:?} → {cuoi:?}");
    assert!((cuoi.x - dau.x).abs() < 1.0, "ngang trôi: {dau:?} → {cuoi:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// File trộn dọc / ngang, vừa ngang, cuộn liên tiếp: trang nào cũng đúng bề ngang khung (không cuộn ngang), cuộn
/// sang trang khác khổ không đổi bố cục / không kéo vị trí cuộn.
#[test]
fn vua_ngang_tron_doc_ngang_khong_cuon_ngang() {
    let d = thu_muc_mau("tron", &[("a.pdf", 3)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    man.borrow_mut().kho_trang = vec![(595.0, 842.0), (842.0, 595.0), (595.0, 842.0)];
    h.run_steps(4);
    let rong: Vec<f32> = man.borrow().bo_cuc_cu.iter().map(|b| b.2.x).collect();
    assert!(rong.iter().all(|w| (w - rong[0]).abs() < 0.5), "mọi trang cùng bề ngang khung: {rong:?}");
    man.borrow_mut().cuon_toi = Some(1);
    h.run_steps(4);
    let m = man.borrow();
    let y_trang2 = m.bo_cuc_cu[1].1 - thiet_ke::DEM_TREN_TRANG;
    assert_eq!(m.cuon_goc.x, 0.0, "không cuộn ngang");
    assert!((m.cuon_goc.y - y_trang2).abs() < 1.0, "cuộn tới trang ngang rồi đứng yên: {} vs {y_trang2}", m.cuon_goc.y);
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

/// Nơi lưu kết quả nằm ở Cấu hình › Xuất file (không còn trên màn chính): đổi Ghi đè / Cạnh file gốc / Thư mục riêng
/// → dựng lại đích, Ghi đè thì đích = nguồn.
#[test]
fn noi_luu_ket_qua_chon_o_cau_hinh() {
    use egui_kittest::kittest::Queryable;
    let d = thu_muc_mau("ghi_de_cfg", &[("a.pdf", 1), ("b.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    // Tab Cấu hình: bản nháp theo thư mục, chọn "Ghi đè file gốc" ở combo "Lưu kết quả"
    let tab = std::rc::Rc::new(std::cell::RefCell::new(TabXoaGhim { thu_muc: man.cau_hinh_thu_muc(), mo_hinh: None }));
    let t2 = tab.clone();
    let mut da_cai = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        t2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
    });
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Lưu kết quả").click();
    h.run_steps(2);
    h.get_by_label("Ghi đè file gốc").click();
    h.run_steps(2);
    let c = tab.borrow().thu_muc.clone().unwrap();
    assert!(c.ghi.ghi_de, "chọn Ghi đè → bật ghi đè trong bản nháp");
    man.ap_cau_hinh_thu_muc(c);
    assert!(man.bo.tm.ghi.ghi_de);
    assert!(man.ds.iter().all(|(n, dich)| n == dich), "đích = nguồn");
    // Chọn Thư mục riêng lại: về nhân bản, đích khác nguồn
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Lưu kết quả").click();
    h.run_steps(2);
    h.get_by_label("Thư mục riêng").click();
    h.run_steps(2);
    let c = tab.borrow().thu_muc.clone().unwrap();
    assert!(!c.ghi.ghi_de && c.ghi.kieu == KieuGhi::NhanBan);
    man.ap_cau_hinh_thu_muc(c);
    assert!(!man.bo.tm.ghi.ghi_de && man.ds.iter().all(|(n, dich)| n != dich));
    // Thư mục đích nằm trong nguồn → từ chối phần đích
    let mut c = man.cau_hinh_thu_muc().unwrap();
    c.ghi.thu_muc = Some(d.join("trong"));
    man.ap_cau_hinh_thu_muc(c);
    assert!(man.bo.tm.ghi.thu_muc.is_none(), "đích trong nguồn bị từ chối");
    let _ = std::fs::remove_dir_all(&d);
}

/// Bấm Thực hiện luôn mở hộp (không chạy ngay); trạng thái chưa đọc xong thì chưa mở; thao tác vừa vẽ rồi rời file
/// vẫn tính "có sửa".
#[test]
fn bam_thuc_hien_mo_hop_va_chua_chay_ngay() {
    use hop_thuc_hien::Hop;
    let d = thu_muc_mau("hoi_chay", &[("a.pdf", 1), ("b.pdf", 1), ("c.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    man.chon_chay = vec![true; man.ds.len()];
    // Trạng thái đang đọc ở nền → bấm chưa mở hộp, chưa chạy
    if man.nhan_tt.is_some() {
        man.bam_chay(false);
        assert!(man.hoi_chay.is_none() && man.chay.is_none());
    }
    let het_han = std::time::Instant::now() + Duration::from_secs(10);
    while man.nhan_tt.is_some() && std::time::Instant::now() < het_han {
        std::thread::sleep(Duration::from_millis(20));
        man.nhan_trang_thai();
    }
    assert!(man.nhan_tt.is_none(), "đọc trạng thái phải xong");
    let dau = man.chon;
    man.bo.vf.vung = vec![Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Xoa, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.1, rong: 0.1, cao: 0.1, rong_px: 0, cao_px: 0, muc: 52 }];
    let khac = (0..3).find(|&i| i != dau).unwrap();
    man.chon_file(khac);
    assert!(man.da_sua(dau), "file vừa vẽ rồi rời đi vẫn là có sửa");
    bam_chay_cho(&mut man, false);
    let Some(Hop::ThucHien(h)) = man.hoi_chay.clone() else { panic!("phải mở hộp Thực hiện") };
    assert_eq!((h.sua, h.khong_sua), ((0..3).collect::<Vec<_>>(), vec![]), "chưa chạy file nào → cả 3 đều cần chạy");
    assert!(man.chay.is_none(), "chưa chạy khi đang hỏi");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------- Thanh công cụ 1 hàng, Trang chọn, phím tắt ----------------

/// Màn mở thư mục 1 file `so_trang` trang, đã đọc xong số trang.
fn man_nhieu_trang(ten: &str, so_trang: usize) -> (std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, egui_kittest::Harness<'static>, PathBuf) {
    let d = thu_muc_mau(ten, &[("a.pdf", so_trang)]);
    let mut man = man_khong_but();
    man.mo_thu_muc(d.clone());
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    cho_so_trang(&man, &mut h, so_trang);
    (man, h, d)
}

#[test]
fn nut_pham_vi_doi_pham_vi_va_ap_cho_goc_mep() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_nhieu_trang("pham_vi", 4);
    assert_eq!(man.borrow().loc_trang, LocTrang::TatCa, "Xóa ghim mặc định Mọi trang");
    for (ten, mong) in [("Trang lẻ", LocTrang::Le), ("Trang chẵn", LocTrang::Chan), ("Trang chọn", LocTrang::TrangChon), ("Mọi trang", LocTrang::TatCa)] {
        h.get_by_label(ten).click();
        h.run_steps(2);
        assert_eq!(man.borrow().loc_trang, mong, "{ten}");
    }
    // Mép trên theo Trang chẵn → 1 vùng chung; theo Trang chọn (2 trang) → 2 vùng riêng
    h.get_by_label("Trang chẵn").click();
    h.run_steps(2);
    h.get_by_label("Mép trên").click();
    h.run_steps(2);
    assert_eq!(man.borrow().bo.tm.vung.iter().filter(|z| z.vi_tri == ViTri::CanhTren).map(|z| z.ap_trang).collect::<Vec<_>>(), vec![ApTrang::Chan]);
    // Vùng vừa bật đang được chọn: đổi phạm vi lúc này sẽ đổi phạm vi của nó; bỏ chọn để chỉ đổi phạm vi cho lần bấm sau
    man.borrow_mut().bo.chon.clear();
    h.get_by_label("Trang chọn").click();
    h.run_steps(2);
    {
        let mut m = man.borrow_mut();
        m.bam_trang(1, PhimPhu { ctrl: false, shift: false }, false);
        m.bam_trang(3, PhimPhu { ctrl: true, shift: false }, false);
        assert_eq!(m.ds_trang_chon(), vec![1, 3]);
    }
    h.get_by_label("Góc trên trái").click();
    h.run_steps(2);
    let m = man.borrow();
    assert_eq!(m.bo.vf.vung.iter().map(|z| (z.vi_tri, z.ap_trang)).collect::<Vec<_>>(), vec![(ViTri::GocTrenTrai, ApTrang::MotTrang(1)), (ViTri::GocTrenTrai, ApTrang::MotTrang(3))]);
    assert!(m.bo.tm.vung.iter().all(|z| z.vi_tri != ViTri::GocTrenTrai), "Trang chọn không vào vùng chung");
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trang_chon_ctrl_shift_tren_cot_trang_thu_nho() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_nhieu_trang("trang_chon", 5);
    h.run_steps(3);
    let ctrl = egui::Modifiers::COMMAND;
    // Bấm = chỉ trang đó
    h.get_by_label("Trang thu nhỏ 2").click();
    h.run_steps(2);
    assert_eq!((man.borrow().trang, man.borrow().ds_trang_chon()), (1, vec![1]));
    // Ctrl + bấm: thêm trang 4, rồi bỏ trang 2
    voi_phim_phu(&mut h, ctrl, |h| {
        h.get_by_label("Trang thu nhỏ 4").click();
        h.run_steps(2);
    });
    assert_eq!(man.borrow().ds_trang_chon(), vec![1, 3]);
    assert_eq!(man.borrow().so_trang_chon(), 2);
    voi_phim_phu(&mut h, ctrl, |h| {
        h.get_by_label("Trang thu nhỏ 2").click();
        h.run_steps(2);
    });
    assert_eq!(man.borrow().ds_trang_chon(), vec![3]);
    // Bấm trang 1 rồi Shift + bấm trang 3 → dải 1..=3
    h.get_by_label("Trang thu nhỏ 1").click();
    h.run_steps(2);
    voi_phim_phu(&mut h, egui::Modifiers::SHIFT, |h| {
        h.get_by_label("Trang thu nhỏ 3").click();
        h.run_steps(2);
    });
    assert_eq!(man.borrow().ds_trang_chon(), vec![0, 1, 2]);
    // Ctrl+A ở cột trang thu nhỏ → mọi trang; Esc → về trang đang xem
    voi_phim_phu(&mut h, ctrl, |h| {
        h.key_press(egui::Key::A);
        h.run_steps(2);
    });
    assert_eq!(man.borrow().ds_trang_chon(), vec![0, 1, 2, 3, 4]);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(man.borrow().ds_trang_chon().len(), 1);
    // Huy hiệu số trang ở nút Trang chọn khi chọn nhiều trang: ds áp đúng số trang chọn
    man.borrow_mut().chon_trang.chon_het(5);
    h.run_steps(2);
    assert_eq!(man.borrow().so_trang_chon(), 5);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn phim_r_shift_r_xoay_theo_pham_vi_va_trang_chon() {
    let (man, mut h, d) = man_nhieu_trang("phim_r", 4);
    // Mọi trang: R ×2 → 1 mục chung 180°
    h.key_press(egui::Key::R);
    h.run_steps(2);
    h.key_press(egui::Key::R);
    h.run_steps(2);
    assert_eq!(man.borrow().bo.tm.thao_tac, vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 180 }]);
    // Shift+R: +180° → về 0, mục Mọi trang biến mất
    voi_phim_phu(&mut h, egui::Modifiers::SHIFT, |h| {
        h.key_press(egui::Key::R);
        h.run_steps(2);
    });
    assert!(man.borrow().bo.tm.thao_tac.is_empty());
    // Trang chọn 2 trang → R tạo 2 mục riêng, không đụng mức chung
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.chon_cong_cu(CongCu::XoaGhim);
        m.chon_loc_trang(LocTrang::TrangChon);
        m.bam_trang(0, PhimPhu::default(), false);
        m.bam_trang(2, PhimPhu { ctrl: true, shift: false }, false);
    }
    h.key_press(egui::Key::R);
    h.run_steps(2);
    let m = man.borrow();
    assert!(m.bo.tm.thao_tac.is_empty());
    assert_eq!(m.bo.vf.thao_tac.iter().map(|t| (t.ap_trang, t.gia_tri)).collect::<Vec<_>>(), vec![(ApTrang::MotTrang(0), 90), (ApTrang::MotTrang(2), 90)]);
    assert_eq!((m.bo.bien_doi(0).xoay, m.bo.bien_doi(1).xoay, m.bo.bien_doi(2).xoay), (90, 0, 90));
    drop(m);
    // Nút Trái 90° cũng áp theo Trang chọn
    use egui_kittest::kittest::Queryable;
    h.get_by_label("Trái 90°").click();
    h.run_steps(2);
    assert_eq!((man.borrow().bo.bien_doi(0).xoay, man.borrow().bo.bien_doi(1).xoay), (0, 0));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn phim_ngoac_vuong_nghieng_nut_buoc_va_ve_0() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_nhieu_trang("nghieng", 3);
    let nghieng = |m: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>| m.borrow().bo.bien_doi(0).nghieng;
    h.key_press(egui::Key::CloseBracket);
    h.run_steps(2);
    assert_eq!(nghieng(&man), 1, "] = +0,1°");
    h.key_press(egui::Key::OpenBracket);
    h.run_steps(2);
    h.key_press(egui::Key::OpenBracket);
    h.run_steps(2);
    assert_eq!(nghieng(&man), -1, "[ = −0,1°");
    voi_phim_phu(&mut h, egui::Modifiers::SHIFT, |h| {
        h.key_press(egui::Key::CloseBracket);
        h.run_steps(2);
    });
    assert_eq!(nghieng(&man), 9, "Shift + ] = +1°");
    voi_phim_phu(&mut h, egui::Modifiers::ALT, |h| {
        h.key_press(egui::Key::CloseBracket);
        h.run_steps(2);
    });
    assert_eq!(nghieng(&man), 59, "Alt + ] = +5°");
    // Nút + và − của thanh
    h.get_by_label("Nghiêng +0,1°").click();
    h.run_steps(2);
    assert_eq!(nghieng(&man), 60);
    h.get_by_label("Nghiêng −0,1°").click();
    h.run_steps(2);
    assert_eq!(nghieng(&man), 59);
    // Mọi trang: góc là mục chung; kẹp ±45°
    assert_eq!(man.borrow().bo.tm.thao_tac.len(), 1);
    man.borrow_mut().bo.dat_nghieng(&Muc::Chung(ApTrang::TatCa), 449, true);
    h.key_press(egui::Key::CloseBracket);
    h.run_steps(2);
    h.key_press(egui::Key::CloseBracket);
    h.run_steps(2);
    assert_eq!(nghieng(&man), 450);
    // Phím 0 và nút "Nghiêng về 0°"
    h.key_press(egui::Key::Num0);
    h.run_steps(2);
    assert_eq!(nghieng(&man), 0);
    assert!(man.borrow().bo.tm.thao_tac.is_empty(), "về 0 ở Mọi trang → bỏ mục");
    man.borrow_mut().bo.dat_nghieng(&Muc::Chung(ApTrang::TatCa), 77, true);
    h.run_steps(2);
    h.get_by_label("Nghiêng về 0°").click();
    h.run_steps(2);
    assert_eq!(nghieng(&man), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn alt_mui_ten_chuyen_file_truoc_sau() {
    let d = thu_muc_mau("alt_mui_ten", &[("a.pdf", 1), ("b.pdf", 1), ("c.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    h.run_steps(3);
    assert_eq!(man.borrow().chon, 0);
    voi_phim_phu(&mut h, egui::Modifiers::ALT, |h| {
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(2);
        assert_eq!(man.borrow().chon, 1);
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(2);
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(2);
        assert_eq!(man.borrow().chon, 2, "không vượt file cuối");
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        assert_eq!(man.borrow().chon, 1);
    });
    // Không có Alt: mũi tên không chuyển file
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(man.borrow().chon, 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn tab_doi_cong_cu_moi_cong_cu_nho_pham_vi_rieng() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_nhieu_trang("tab", 3);
    assert_eq!((man.borrow().cong_cu, man.borrow().loc_trang), (CongCu::XoaGhim, LocTrang::TatCa));
    h.get_by_label("Trang chẵn").click();
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(man.borrow().cong_cu, CongCu::Crop);
    assert_eq!(man.borrow().loc_trang, LocTrang::TrangChon, "Crop mặc định Trang chọn");
    assert!(h.query_by_label("Góc trên trái").is_none(), "Crop không có 4 góc");
    h.get_by_label("Khung giữ");
    h.get_by_label("Frame");
    h.get_by_label("Trang lẻ").click();
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    assert_eq!((man.borrow().cong_cu, man.borrow().loc_trang), (CongCu::XoaGhim, LocTrang::Chan), "Xóa ghim nhớ Trang chẵn");
    h.get_by_label("Crop").click();
    h.run_steps(2);
    assert_eq!(man.borrow().loc_trang, LocTrang::Le, "Crop nhớ Trang lẻ");
    // Mép trái ở Crop = dải cắt 3 % (không vào nhóm xoá), theo phạm vi Trang lẻ
    h.get_by_label("Mép trái").click();
    h.run_steps(2);
    let m = man.borrow();
    let z = m.bo.tm.vung.iter().find(|z| z.vi_tri == ViTri::CanhTrai).expect("dải cắt");
    assert_eq!((z.loai, z.ap_trang), (LoaiVung::Cat, ApTrang::Le));
    assert!((z.rong - 0.03).abs() < 1e-9);
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nut_thuc_hien_hien_so_file_can_chay() {
    use egui_kittest::kittest::Queryable;
    let d = thu_muc_mau("thuc_hien", &[("a.pdf", 1), ("b.pdf", 1)]);
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    h.run_steps(3);
    let n = man.borrow().can_chay().len();
    h.get_by_label(&format!("Thực hiện ({n})"));
    assert!(n >= 1);
    // Bỏ tick 1 file → số trên nút giảm
    man.borrow_mut().chon_chay[0] = false;
    h.run_steps(2);
    let n2 = man.borrow().can_chay().len();
    assert_eq!(n2, n - 1);
    h.get_by_label(&format!("Thực hiện ({n2})"));
    // Chưa mở thư mục: màn đầu, không có nút Thực hiện (thanh công cụ ẩn), có nút mở thư mục
    let (_, mut h2) = khung_thu(ManXoaGhim::default(), 1600.0, 900.0);
    h2.run_steps(2);
    assert!(h2.query_by_label("Thực hiện (0)").is_none());
    h2.get_by_role_and_label(egui::accesskit::Role::Button, "Mở thư mục");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mo_file_doi_vung_rieng_cu_sang_trang_chon() {
    use crate::chuc_nang::xoa_ghim::core::kho::VungFile;
    let d = thu_muc_mau("chuyen_cu", &[("a.pdf", 3)]);
    // Vùng xoá riêng kiểu cũ: áp Mọi trang của file
    let id = crate::chung::kho::ids_cua(&[d.join("a.pdf")])[0].expect("id nội dung");
    let cu = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Xoa, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.1, rong: 0.2, cao: 0.2, rong_px: 0, cao_px: 0, muc: 52 };
    {
        let mut k = crate::chuc_nang::xoa_ghim::core::kho::kho();
        crate::chuc_nang::xoa_ghim::core::kho::ghi_vung_file(&mut k, id, &VungFile { luc: 1, vung: vec![cu], thao_tac: Vec::new(), net: Vec::new() });
        k.day().unwrap();
    }
    let mut man = ManXoaGhim::default();
    man.mo_thu_muc(d.clone());
    assert_eq!(man.bo.vf.vung.len(), 1, "chưa biết số trang: giữ nguyên");
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    cho_so_trang(&man, &mut h, 3);
    let m = man.borrow();
    assert_eq!(m.bo.vf.vung.iter().map(|z| z.ap_trang).collect::<Vec<_>>(), vec![ApTrang::MotTrang(0), ApTrang::MotTrang(1), ApTrang::MotTrang(2)], "mỗi trang 1 vùng riêng");
    drop(m);
    // Đã lưu: mở lại thấy đúng dạng mới (không chuyển lần nữa)
    let mut lai = ManXoaGhim::default();
    lai.mo_thu_muc(d.clone());
    assert_eq!(lai.bo.vf.vung.len(), 3);
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------- Hộp Thực hiện, chạy thật với thao tác chung + riêng, chặn khi còn Nghi ----------------

mod thuc_hien {
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, CauHinhGhi, NhanDuyet, VungFile};
    use crate::chuc_nang::xoa_ghim::core::xuat::TrangThai;
    use hop_thuc_hien::{CheDoLuu, ConNghi, Hop};

    pub(super) fn tt(loai: LoaiThaoTac, ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai, ap_trang, gia_tri }
    }

    /// Màn mở thư mục `d` với lượt license giả (cho chạy thật).
    pub(super) fn man_chay_duoc(d: &Path) -> ManXoaGhim {
        let mut man = ManXoaGhim { license: crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10))), ..Default::default() };
        man.mo_thu_muc(d.to_path_buf());
        cho_trang_thai(&mut man);
        man
    }

    pub(super) fn cho_trang_thai(man: &mut ManXoaGhim) {
        let het_han = Instant::now() + Duration::from_secs(10);
        while man.nhan_tt.is_some() && Instant::now() < het_han {
            std::thread::sleep(Duration::from_millis(20));
            man.nhan_trang_thai();
        }
        assert!(man.nhan_tt.is_none(), "đọc trạng thái phải xong");
    }

    /// Chờ lượt chạy xong và trạng thái được đọc lại.
    pub(super) fn chay_xong(man: &mut ManXoaGhim) {
        let het_han = Instant::now() + Duration::from_secs(60);
        while man.chay.is_some() && Instant::now() < het_han {
            man.nhan_chay();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(man.chay.is_none(), "chạy phải xong");
        cho_trang_thai(man);
    }

    /// Bấm nút chính của hộp Thực hiện đang mở.
    pub(super) fn ok_hop(man: &mut ManXoaGhim) {
        let Some(Hop::ThucHien(h)) = man.hoi_chay.take() else { panic!("không có hộp Thực hiện") };
        man.xac_nhan_thuc_hien(h);
    }

    /// Như `khung_thu` nhưng cấu hình chung giữ qua các khung hình (như app thật: màn đổi → app ghi lại).
    fn khung_co_cfg(man: ManXoaGhim, cfg: std::rc::Rc<std::cell::RefCell<CauHinhXoaGhim>>) -> (std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, egui_kittest::Harness<'static>) {
        let man = std::rc::Rc::new(std::cell::RefCell::new(man));
        let m2 = man.clone();
        let mut da_cai = false;
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            m2.borrow_mut().ve(ui, &mut cfg.borrow_mut());
        });
        (man, h)
    }

    fn goc_cua_trang(p: &Path, so: i32) -> i32 {
        let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
        doc.find_page(so).unwrap().get_dict_inheritable("Rotate").unwrap().map_or(0, |v| v.as_int().unwrap())
    }

    fn so_trang_pdf(p: &Path) -> i32 {
        mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap().page_count().unwrap()
    }

    fn id_cua(p: &Path) -> crate::chung::kho::Id {
        crate::chung::kho::ids_cua(&[p.to_path_buf()])[0].expect("id nội dung")
    }

    #[test]
    fn chay_that_xoay_chung_ap_moi_file_da_tick_trang_chon_thang_va_header_ket_qua() {
        let d = thu_muc_mau("xoay_chung", &[("a.pdf", 3), ("b.pdf", 3), ("c.pdf", 3)]);
        let mut man = man_chay_duoc(&d);
        let (cua_dang_xem, khac) = (man.ds[man.chon].1.clone(), man.ds.iter().position(|(n, _)| *n != man.ds[man.chon].0).unwrap());
        // Chung: Mọi trang 90°. Riêng file đang xem: Trang chọn trang 3 → 180° (thắng Mọi trang)
        man.bo.tm.thao_tac = vec![tt(LoaiThaoTac::Xoay, ApTrang::TatCa, 90)];
        man.bo.vf.thao_tac = vec![tt(LoaiThaoTac::Xoay, ApTrang::MotTrang(2), 180)];
        man.bo.doi_rieng = true;
        man.chon_chay[2.min(man.ds.len() - 1)] = false; // bỏ tick 1 file: không được chạy
        let bo_tick = man.ds.iter().enumerate().find(|(i, _)| !man.chon_chay[*i]).map(|(i, _)| i).unwrap();
        bam_chay_cho(&mut man, false);
        assert!(matches!(man.hoi_chay, Some(Hop::ThucHien(_))), "luôn hiện hộp");
        ok_hop(&mut man);
        chay_xong(&mut man);
        let sau: Vec<Vec<i32>> = (0..3).map(|i| (0..3).map(|p| if man.ds[i].1.exists() { goc_cua_trang(&man.ds[i].1, p) } else { -1 }).collect()).collect();
        for (i, g) in sau.iter().enumerate() {
            let mong = if i == bo_tick {
                vec![-1; 3]
            } else if man.ds[i].1 == cua_dang_xem {
                vec![90, 90, 180]
            } else {
                vec![90, 90, 90]
            };
            assert_eq!(*g, mong, "file {i}: xoay chung áp mọi file đã tick, Trang chọn của file đang xem thắng ở trang 3");
        }
        assert!(khac < 3);
        // Hộp kết quả: dòng đầu theo số liệu thật
        let x = man.da_chay.as_ref().expect("có hộp kết quả");
        let td = x.tieu_de();
        assert!(td.starts_with("✓ Đã xong 2 file (0 trang xoá ghim · 0 crop · 6 xoay) · ") && td.ends_with(" giây"), "{td}");
        assert!(x.noi_luu().starts_with("Đã lưu (Thư mục riêng): "), "{}", x.noi_luu());
        assert_eq!(man.toast_xong.as_ref().map(|t| t.0.as_str()), Some("Thực hiện xong — 2 file"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn co_sua_tinh_ca_xoay_rieng_cua_file_khong_dang_xem_va_chi_file_co_sua_chay_dung_tap() {
        let d = thu_muc_mau("co_sua", &[("a.pdf", 2), ("b.pdf", 3), ("c.pdf", 4)]);
        let mut man = man_chay_duoc(&d);
        bam_chay_cho(&mut man, false);
        ok_hop(&mut man);
        chay_xong(&mut man);
        let tat_ca: Vec<usize> = (0..3).collect();
        assert!(tat_ca.iter().all(|&i| !man.da_sua(i)), "vừa chạy xong đúng cấu hình: không file nào có sửa");
        assert!(man.can_chay().is_empty());
        // File không đang xem chỉ có xoay riêng (ghi ở kho như màn đã lưu) → có sửa, mã cấu hình đổi
        let khac = (0..3).find(|&i| i != man.chon).unwrap();
        let dang_xem = man.chon;
        kho_xg::ghi_vung_file(&mut kho_xg::kho(), id_cua(&man.ds[khac].0), &VungFile { luc: 1, thao_tac: vec![tt(LoaiThaoTac::Xoay, ApTrang::MotTrang(0), 90)], ..Default::default() });
        man.doc_trang_thai();
        cho_trang_thai(&mut man);
        assert_eq!(man.trang_thai_file(khac), Some(TrangThai::DaXoa { dung_cau_hinh: false }));
        assert!(man.da_sua(khac) && !man.da_sua(dang_xem), "chỉ file có xoay riêng là có sửa");
        // File đang xem: nghiêng riêng vừa đặt (chưa lưu) cũng tính
        man.bo.vf.thao_tac = vec![tt(LoaiThaoTac::Nghieng, ApTrang::MotTrang(0), 20)];
        man.bo.doi_rieng = true;
        assert!(man.da_sua(dang_xem));
        // Hộp: có cả hai loại → hỏi phạm vi; mặc định Chỉ file có sửa; Tất cả chạy cả 3
        bam_chay_cho(&mut man, false);
        let Some(Hop::ThucHien(mut h)) = man.hoi_chay.clone() else { panic!("phải mở hộp") };
        let mut sua = vec![khac, dang_xem];
        sua.sort_unstable();
        assert_eq!((h.sua.clone(), h.khong_sua.len(), h.co_ca_hai(), h.tat_ca), (sua.clone(), 1, true, false));
        assert_eq!(h.viec(), sua);
        h.tat_ca = true;
        assert_eq!(h.viec(), tat_ca);
        // Chạy "Chỉ file có sửa": đúng 2 file ra
        ok_hop(&mut man);
        chay_xong(&mut man);
        assert_eq!(man.so_da_xoa, Some((2, 2)), "{:?}", man.da_chay);
        assert!(!man.da_sua(khac) && !man.da_sua(dang_xem), "chạy xong → không còn sửa");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tu_nghieng_nghieng_chung_duoc_tinh_cho_file_dang_xem_ca_khi_chua_luu() {
        let d = thu_muc_mau("tay_chung", &[("a.pdf", 1)]);
        let mut man = man_chay_duoc(&d);
        bam_chay_cho(&mut man, false);
        ok_hop(&mut man);
        chay_xong(&mut man);
        assert!(!man.da_sua(0));
        // Nghiêng chung của thư mục (tổng góc) thay đổi → file đã chạy thành "cấu hình đã đổi"
        man.bo.tm.thao_tac = vec![tt(LoaiThaoTac::Nghieng, ApTrang::TatCa, 15)];
        assert_eq!(man.trang_thai_file(0), Some(TrangThai::DaXoa { dung_cau_hinh: false }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hop_ba_cach_luu_huy_va_nhan_nho_chon_san_hop_van_hien() {
        use egui_kittest::kittest::Queryable;
        let d = thu_muc_mau("hop_luu", &[("a.pdf", 1), ("b.pdf", 1)]);
        let man = man_chay_duoc(&d);
        let cfg = std::rc::Rc::new(std::cell::RefCell::new(CauHinhXoaGhim::default()));
        let (man, mut h) = khung_co_cfg(man, cfg.clone());
        h.run_steps(3);
        bam_chay_cho_khung(&man, &mut h, false);
        h.run_steps(3);
        for nhan in ["Thư mục riêng", "Cạnh file gốc", "Ghi đè file gốc", "Nhớ lựa chọn này", "Huỷ"] {
            h.get_by_label(nhan);
        }
        assert!(h.query_by_label("Chỉ file có sửa (2)").is_none(), "chưa có file không sửa → không hỏi phạm vi");
        let che_do = |m: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>| match &m.borrow().hoi_chay {
            Some(Hop::ThucHien(h)) => h.che_do(),
            _ => panic!("hộp không mở"),
        };
        assert_eq!(che_do(&man), CheDoLuu::ThuMucRieng, "chọn sẵn theo nơi lưu của thư mục");
        // Ghi đè: nút chính đỏ, đổi nhãn
        h.get_by_label("Ghi đè file gốc").click();
        h.run_steps(2);
        assert_eq!(che_do(&man), CheDoLuu::GhiDe);
        h.get_by_label("Ghi đè & thực hiện (2)");
        // Esc = huỷ: không đổi nơi lưu của thư mục, không chạy
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(man.borrow().hoi_chay.is_none() && man.borrow().chay.is_none());
        assert_eq!(man.borrow().bo.tm.ghi, CauHinhGhi::default());
        // Cạnh file gốc + Nhớ + Enter: nơi lưu của thư mục đổi, đích dựng lại, chạy ra file cạnh gốc
        bam_chay_cho_khung(&man, &mut h, false);
        h.run_steps(3);
        h.get_by_label("Cạnh file gốc").click();
        h.run_steps(2); // mỗi lần bấm một khung hình: hai cú bấm dồn một khung chỉ ăn cú sau
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Nhớ lựa chọn này").click();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        {
            let m = man.borrow();
            assert_eq!(m.bo.tm.ghi.kieu, KieuGhi::CanhFile);
            assert!(m.ds.iter().all(|(n, dich)| dich.file_name().unwrap().to_string_lossy() == format!("{}_xoaghim.pdf", n.file_stem().unwrap().to_string_lossy())), "{:?}", m.ds);
            assert!(m.chay.is_some() || m.da_chay.is_some(), "đã chạy");
        }
        assert_eq!(cfg.borrow().nho_thuc_hien, Some((KieuGhi::CanhFile, false)), "lựa chọn nhớ được trả về cho app ghi cấu hình");
        chay_xong(&mut man.borrow_mut());
        assert!(d.join("a_xoaghim.pdf").exists() && d.join("b_xoaghim.pdf").exists());
        // Lần sau: chọn sẵn lựa chọn đã nhớ nhưng hộp vẫn hiện; đổi sang cách khác rồi bỏ tick → xoá lựa chọn nhớ
        man.borrow_mut().da_chay = None;
        bam_chay_cho_khung(&man, &mut h, true);
        h.run_steps(3);
        assert_eq!(che_do(&man), CheDoLuu::CanhFileGoc);
        h.get_by_label("Nhớ lựa chọn này");
        {
            let mut m = man.borrow_mut();
            let Some(Hop::ThucHien(hop)) = m.hoi_chay.as_mut() else { panic!() };
            assert!(hop.nho && hop.tat_ca, "Nhớ đang bật; Chạy lại mọi file → Tất cả");
        }
        h.get_by_label("Thư mục riêng").click();
        h.run_steps(2);
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Nhớ lựa chọn này").click();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(cfg.borrow().nho_thuc_hien, None, "bỏ tick Nhớ → không còn chọn sẵn");
        assert_eq!(man.borrow().bo.tm.ghi.kieu, KieuGhi::NhanBan);
        chay_xong(&mut man.borrow_mut());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nho_chon_san_cach_da_nho_ke_ca_ghi_de_va_ghi_de_nap_lai_file_dang_xem() {
        let d = thu_muc_mau("nho_ghi_de", &[("a.pdf", 2)]);
        let mut man = ManXoaGhim { license: crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10))), ..Default::default() };
        man.cfg.nho_thuc_hien = Some((KieuGhi::NhanBan, true));
        man.mo_thu_muc(d.clone());
        cho_trang_thai(&mut man);
        bam_chay_cho(&mut man, false);
        let Some(Hop::ThucHien(h)) = &man.hoi_chay else { panic!("hộp luôn hiện") };
        assert_eq!(h.che_do(), CheDoLuu::GhiDe, "chọn sẵn Ghi đè theo lựa chọn đã nhớ");
        assert!(!man.bo.tm.ghi.ghi_de, "chọn sẵn chưa đổi nơi lưu của thư mục");
        man.bo.vf.thao_tac = vec![tt(LoaiThaoTac::Xoay, ApTrang::MotTrang(0), 180), tt(LoaiThaoTac::Xoay, ApTrang::MotTrang(1), 180)];
        man.bo.doi_rieng = true;
        let truoc = std::fs::read(d.join("a.pdf")).unwrap();
        let the_he = man.the_he;
        ok_hop(&mut man);
        chay_xong(&mut man);
        assert!(man.bo.tm.ghi.ghi_de);
        assert_ne!(std::fs::read(d.join("a.pdf")).unwrap(), truoc, "file nguồn bị thay");
        assert_eq!((goc_cua_trang(&d.join("a.pdf"), 0), goc_cua_trang(&d.join("a.pdf"), 1)), (180, 180));
        assert!(man.the_he > the_he, "ghi đè → nạp lại file đang xem");
        assert!(man.da_chay.as_ref().unwrap().noi_luu().ends_with("đã nạp lại file đang xem"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn con_nghi_chua_duyet_chan_thuc_hien_duyet_xong_thi_chay_va_bo_trang_trang() {
        use crate::chung::pdf::cache_trang::TrangCache;
        use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
        use crate::chung::phan_tich::dung_luong::ThongTinTrang;
        use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;
        use egui_kittest::kittest::Queryable;
        let d = thu_muc_mau("chan_nghi", &[("a.pdf", 3)]);
        let id = id_cua(&d.join("a.pdf"));
        let trang = |dam: f32| TrangCache { thong_tin: ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 }, ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None }), trang_thai: 0 };
        // Trang 0 dưới ngưỡng Trắng (chưa duyệt), 2 trang nội dung
        kho_xg::ghi_quet(&mut kho_xg::kho(), id, &[trang(0.004), trang(0.3), trang(0.3)]);
        let man = man_chay_duoc(&d);
        let (man, mut h) = khung_thu(man, 1400.0, 900.0);
        h.run_steps(3);
        bam_chay_cho_khung(&man, &mut h, false);
        h.run_steps(3);
        assert!(matches!(man.borrow().hoi_chay, Some(Hop::ChuaThucHien(ConNghi { trang: 1, xoay: 0 }))), "còn 1 trang Nghi trắng → chặn");
        assert!(man.borrow().chay.is_none());
        // Hai nút cùng nhãn "Đóng": ✕ ở đầu hộp và nút ở chân hộp → chân hộp nằm thấp hơn
        let dong: Vec<_> = h.query_all_by_label("Đóng").collect();
        assert_eq!(dong.len(), 2, "✕ đầu hộp + nút Đóng ở chân hộp");
        assert!(dong.iter().map(|n| n.rect().top()).fold(f32::MIN, f32::max) > dong.iter().map(|n| n.rect().top()).fold(f32::MAX, f32::min));
        assert!(h.query_by_label("Duyệt Nghi xoay").is_none(), "không có Nghi xoay thì không có nút");
        h.get_by_label("Duyệt Nghi trắng").click();
        h.run_steps(3);
        assert!(man.borrow().yeu_cau_duyet.is_none(), "màn duyệt lấy yêu cầu ngay");
        assert_eq!(man.borrow().loc_nhan.loc, loc_trang::BoLoc::NghiTrang, "chuyển sang bộ lọc Nghi trắng");
        assert!(man.borrow().hoi_chay.is_none());
        // Cả hai loại: hai nút Duyệt; bấm Duyệt Nghi xoay
        man.borrow_mut().hoi_chay = Some(Hop::ChuaThucHien(ConNghi { trang: 2, xoay: 3 }));
        h.run_steps(3);
        h.get_by_label("Duyệt Nghi trắng");
        h.get_by_label("Duyệt Nghi xoay").click();
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, loc_trang::BoLoc::NghiXoay, "chuyển sang bộ lọc Nghi xoay");
        // Gán Trắng cho trang 0 → hết nghi; hộp Thực hiện mở; chạy bỏ đúng trang đó
        {
            let mut m = man.borrow_mut();
            let k0 = [crate::chuc_nang::xoa_ghim::core::bang_nhan::KhoaTrang { vao: 0, trang: 0 }];
            let doi = m.loc_nhan.bang.gan(crate::chuc_nang::xoa_ghim::core::bang_nhan::LocXg::TatCa, &k0, &k0, NhanDuyet::Trang);
            m.ghi_sua(&doi, true);
        }
        man.borrow_mut().doc_trang_thai();
        cho_trang_thai(&mut man.borrow_mut());
        assert_eq!(man.borrow().so_trang_bo(), 1);
        bam_chay_cho_khung(&man, &mut h, false);
        assert!(matches!(man.borrow().hoi_chay, Some(Hop::ThucHien(_))));
        let mut m = man.borrow_mut();
        ok_hop(&mut m);
        chay_xong(&mut m);
        assert_eq!(so_trang_pdf(&m.ds[0].1), 2, "trang gán Trắng không có trong file ra");
        let td = m.da_chay.as_ref().unwrap().tieu_de();
        assert!(td.contains(" · 1 trang trắng bỏ) · "), "{td}");
        // Bỏ nhãn → mã cấu hình đổi → file có sửa trở lại
        let k0 = [crate::chuc_nang::xoa_ghim::core::bang_nhan::KhoaTrang { vao: 0, trang: 0 }];
        let doi = m.loc_nhan.bang.gan(crate::chuc_nang::xoa_ghim::core::bang_nhan::LocXg::TatCa, &k0, &k0, NhanDuyet::NoiDung);
        m.ghi_sua(&doi, true);
        m.doc_trang_thai();
        cho_trang_thai(&mut m);
        assert!(m.da_sua(0));
        drop(m);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Chỉ trang Nghi của file đã Scan hướng ở Xóa ghim mới chặn Thực hiện: thư mục chỉ Phân tích ở Tách không chặn.
    #[test]
    fn chi_chan_thuc_hien_khi_file_da_scan_huong_o_xoa_ghim() {
        use crate::chung::pdf::cache_trang::TrangCache;
        use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
        use crate::chung::phan_tich::dung_luong::ThongTinTrang;
        use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;
        let d = thu_muc_mau("chan_chi_khi_quet", &[("a.pdf", 3)]);
        let id = id_cua(&d.join("a.pdf"));
        let thong_tin = ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 };
        let trang = |dam: f32| TrangCache { thong_tin, ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None }), trang_thai: 0 };
        // Tách đã Phân tích: trang 0 dưới ngưỡng Trắng, chưa Scan hướng ở Xóa ghim → không chặn
        crate::chung::kho::chung().lock().unwrap().ghi_phan_tich(id, &[trang(0.004), trang(0.3), trang(0.3)]);
        let mut man = man_chay_duoc(&d);
        bam_chay_cho(&mut man, false);
        assert!(matches!(man.hoi_chay, Some(Hop::ThucHien(_))), "chỉ Phân tích ở Tách thì không chặn: {:?}", man.hoi_chay);
        man.hoi_chay = None;
        // Scan hướng ở Xóa ghim chạy xong (kết quả riêng của Xóa ghim, không gộp Tách) → chặn
        kho_xg::ghi_quet(&mut kho_xg::kho(), id, &[trang(0.004), trang(0.3), trang(0.3)]);
        bam_chay_cho(&mut man, false);
        assert!(matches!(man.hoi_chay, Some(Hop::ChuaThucHien(ConNghi { trang: 1, .. }))), "{:?}", man.hoi_chay);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Ghi đè: file đang là kết quả của lần chạy trước (id = id kết quả trong nhật ký) không được xử lý lại — xoay 90°
    /// không thành 180° — mà báo "đã ghi đè trước đó" trong hộp kết quả.
    #[test]
    fn ghi_de_lan_hai_bo_qua_file_da_ghi_de_truoc_khong_xoay_cong_don() {
        let d = thu_muc_mau("ghi_de_lai", &[("a.pdf", 2)]);
        let mut man = man_chay_duoc(&d);
        man.bo.tm.thao_tac = vec![tt(LoaiThaoTac::Xoay, ApTrang::TatCa, 90)];
        bam_chay_cho(&mut man, false);
        let Some(Hop::ThucHien(mut hop)) = man.hoi_chay.take() else { panic!("không có hộp Thực hiện") };
        hop.dat_che_do(CheDoLuu::GhiDe);
        man.xac_nhan_thuc_hien(hop);
        chay_xong(&mut man);
        assert!(man.bo.tm.ghi.ghi_de);
        assert_eq!(goc_cua_trang(&d.join("a.pdf"), 0), 90);
        let sau_lan_1 = std::fs::read(d.join("a.pdf")).unwrap();
        assert!(man.da_chay.as_ref().unwrap().tieu_de().contains("Đã xong 1 file"));
        // Đổi cấu hình (xoay 180°) rồi chạy lại: file đã là kết quả → bỏ qua, nội dung không đổi, báo trong hộp
        man.da_chay = None;
        man.bo.tm.thao_tac = vec![tt(LoaiThaoTac::Xoay, ApTrang::TatCa, 180)];
        man.bo.doi_chung();
        assert!(!man.da_sua(0) && man.can_chay().is_empty(), "file sẽ bị bỏ qua thì không đếm là cần chạy");
        bam_chay_cho(&mut man, true);
        ok_hop(&mut man);
        chay_xong(&mut man);
        assert_eq!(std::fs::read(d.join("a.pdf")).unwrap(), sau_lan_1, "không ghi lại file đã ghi đè");
        assert_eq!(goc_cua_trang(&d.join("a.pdf"), 0), 90, "không cộng dồn 90° + 180°");
        let x = man.da_chay.as_ref().unwrap();
        assert!(x.loi.is_empty(), "bỏ qua không phải lỗi: {:?}", x.loi);
        assert!(x.tieu_de().contains("đã ghi đè trước đó, bỏ qua"), "{}", x.tieu_de());
        assert_eq!(x.bo_qua, vec!["a.pdf".to_string()]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Khổ (rộng, cao) từng trang của file `p`.
    fn kho_cac_trang(p: &Path) -> Vec<(f32, f32)> {
        let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
        (0..doc.page_count().unwrap()).map(|i| doc.load_page(i).unwrap().bounds().map(|k| (k.x1 - k.x0, k.y1 - k.y0)).unwrap()).collect()
    }

    /// File 200 trang: chọn mọi trang (Ctrl+A) rồi bật 4 mép cắt → 800 vùng riêng, lưu, mở lại còn đủ, chạy ra file 200
    /// trang, mỗi trang bị cắt 3 % mỗi mép.
    #[test]
    fn file_200_trang_chon_het_bat_4_mep_800_vung_luu_mo_lai_va_chay_duoc() {
        use egui_kittest::kittest::Queryable;
        let d = thu_muc_mau("800_vung", &[("a.pdf", 200)]);
        let nguon = kho_cac_trang(&d.join("a.pdf"));
        let (man, mut h) = khung_thu(man_chay_duoc(&d), 1900.0, 900.0);
        cho_so_trang(&man, &mut h, 200);
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
        assert_eq!(man.borrow().cong_cu, CongCu::Crop);
        h.get_by_label("Trang thu nhỏ 1").click();
        h.run_steps(2);
        voi_phim_phu(&mut h, egui::Modifiers::COMMAND, |h| {
            h.key_press(egui::Key::A);
            h.run_steps(2);
        });
        assert_eq!(man.borrow().so_trang_chon(), 200);
        for nhan in ["Mép trên", "Mép dưới", "Mép trái", "Mép phải"] {
            h.get_by_label(nhan).click();
            h.run_steps(2);
        }
        {
            let m = man.borrow();
            assert_eq!(m.bo.vf.vung.len(), 800);
            assert!(m.bo.vf.vung.iter().all(|z| z.loai == LoaiVung::Cat && matches!(z.ap_trang, ApTrang::MotTrang(_))));
        }
        man.borrow_mut().ghi_ngay();
        drop(h);
        drop(man);
        // Mở lại thư mục: đủ 800 vùng, chạy được
        let mut lai = man_chay_duoc(&d);
        assert_eq!(lai.bo.vf.vung.len(), 800, "không giới hạn số vùng");
        assert_eq!(lai.can_chay(), vec![0]);
        super::bam_chay_cho(&mut lai, false);
        ok_hop(&mut lai);
        chay_xong(&mut lai);
        let ra = kho_cac_trang(&lai.ds[0].1);
        assert_eq!(ra.len(), 200);
        for (i, ((rw, rh), (w, h))) in ra.iter().zip(&nguon).enumerate() {
            assert!((rw - w * 0.94).abs() < 0.6 && (rh - h * 0.94).abs() < 0.6, "trang {i}: {rw}×{rh} từ {w}×{h}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Thư mục chỉ có vùng xoá (như dữ liệu bản cũ): mở lại không có dải cắt hay thao tác nào, kết quả đã chạy vẫn
    /// "đã xoá" đúng cấu hình, không file nào bị coi là cần chạy lại.
    #[test]
    fn thu_muc_chi_co_vung_xoa_mo_lai_khong_dai_cat_ket_qua_cu_van_da_xoa() {
        let d = thu_muc_mau("thu_muc_cu", &[("a.pdf", 2), ("b.pdf", 1)]);
        let vung = vec![crate::chuc_nang::xoa_ghim::core::vung::co_san(ViTri::GocTrenTrai), crate::chuc_nang::xoa_ghim::core::vung::co_san(ViTri::CanhTrai)];
        kho_xg::ghi_thu_muc(&mut kho_xg::kho(), &d, &kho_xg::ThuMuc { luc: 5, vung: vung.clone(), ..Default::default() });
        let mut man = man_chay_duoc(&d);
        assert_eq!(man.bo.tm.vung, vung);
        super::bam_chay_cho(&mut man, false);
        ok_hop(&mut man);
        chay_xong(&mut man);
        for i in 0..2 {
            assert_eq!(man.trang_thai_file(i), Some(TrangThai::DaXoa { dung_cau_hinh: true }));
        }
        drop(man);
        let lai = man_chay_duoc(&d);
        assert_eq!(lai.bo.tm.vung, vung, "đúng vùng cũ, không thêm dải cắt");
        assert!(lai.bo.tm.vung.iter().all(|v| !v.loai.la_cat()) && lai.bo.tm.thao_tac.is_empty() && lai.bo.vf.vung.is_empty() && lai.bo.vf.thao_tac.is_empty());
        for i in 0..2 {
            assert_eq!(lai.trang_thai_file(i), Some(TrangThai::DaXoa { dung_cau_hinh: true }), "file {i}");
            assert!(!lai.da_sua(i));
        }
        assert!(lai.can_chay().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ===================================================================================================================
// Gốc / Đích biến hình, Crop, khung giữ, dòng trạng thái, đóng đầu vào
// ===================================================================================================================

use super::bien_hinh::BienHinh;

type KhungThu = (std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, egui_kittest::Harness<'static>, PathBuf);

/// Màn mở 1 file `so_trang` trang, tỉ lệ cố định 50 % (trang đầu thấy trọn trong khung), chờ biết số trang.
fn man_goc_dich(ten: &str, so_trang: usize) -> KhungThu {
    let d = thu_muc_mau(ten, &[("a.pdf", so_trang)]);
    let mut man = man_khong_but();
    man.mo_thu_muc(d.clone());
    man.ty_le = TyLe::CoDinh(0.5);
    let (man, mut h) = khung_thu(man, 1600.0, 900.0);
    cho_so_trang(&man, &mut h, so_trang);
    (man, h, d)
}

/// Chờ ảnh trang `t` về tới màn rồi chạy thêm vài khung hình cho ổn định.
fn cho_anh_trang(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, h: &mut egui_kittest::Harness<'static>, t: u32) {
    for _ in 0..400 {
        h.run_steps(1);
        if man.borrow().anh.contains_key(&t) {
            h.run_steps(2);
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("ảnh trang {t} không về");
}

/// Ô trang Gốc `t` trên màn ở khung hình vừa vẽ.
fn o_trang_goc(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, t: u32) -> egui::Rect {
    man.borrow().o_goc_man.iter().find(|(x, _)| *x == t).map(|x| x.1).expect("trang đang thấy")
}

/// Kéo chuột trái từ `a` tới `b` (nhiều bước, thả đúng ở `b`).
fn keo_chuot(h: &mut egui_kittest::Harness<'static>, a: egui::Pos2, b: egui::Pos2) {
    bat_dau_keo_chuot(h, a);
    for i in 1..=4 {
        h.hover_at(a + (b - a) * (i as f32 / 4.0));
        h.run_steps(1);
    }
    tha_chuot(h, b);
}

fn bat_dau_keo_chuot(h: &mut egui_kittest::Harness<'static>, a: egui::Pos2) {
    h.hover_at(a);
    h.run_steps(1);
    h.drag_at(a);
    h.run_steps(1);
    h.hover_at(a + egui::vec2(3.0, 3.0));
    h.run_steps(1);
}

fn tha_chuot(h: &mut egui_kittest::Harness<'static>, b: egui::Pos2) {
    h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
}

/// Số hình chữ nhật phủ hồng (phần bị cắt) trong khung hình vừa vẽ.
fn dem_phu_hong(h: &egui_kittest::Harness<'static>) -> usize {
    fn dem(s: &egui::Shape) -> usize {
        match s {
            egui::Shape::Vec(v) => v.iter().map(dem).sum(),
            egui::Shape::Rect(r) => (r.fill == ve_vung::PHU_HONG) as usize,
            _ => 0,
        }
    }
    h.output().shapes.iter().map(|c| dem(&c.shape)).sum()
}

fn giu_cua(m: &ManXoaGhim) -> Vec<Vung> {
    m.bo.vf.vung.iter().filter(|z| z.loai == LoaiVung::Giu).cloned().collect()
}

/// Khung giữ `z` (lưu theo mm hoặc tỉ lệ) ra tỉ lệ trang gốc `trang`, đúng như lõi dùng.
fn giu_ti_le(m: &ManXoaGhim, z: &Vung, trang: u32) -> KhungCat {
    crate::chuc_nang::xoa_ghim::core::khung_giu::KhungGiu::tu_vung(z).expect("khung giữ").giai(m.bo.kho_goc_mm(trang)).khung
}

#[test]
fn chuot_theo_trang_xoay_va_nghieng_ve_vung_xoa_dung_toa_do_trang_goc() {
    let (man, mut h, d) = man_goc_dich("goc_xoay_nghieng", 1);
    {
        let mut m = man.borrow_mut();
        let tat_ca = Muc::Chung(ApTrang::TatCa);
        assert!(m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &tat_ca, 90, true));
        assert!(m.bo.dat_nghieng(&tat_ca, 100, true));
        m.ve = Some(LoaiVung::Xoa);
    }
    cho_anh_trang(&man, &mut h, 0);
    let r = o_trang_goc(&man, 0);
    let bd = man.borrow().bo.bien_doi(0);
    assert_eq!((bd.xoay, bd.nghieng), (90, 100));
    // Trang xoay ngang: ô rộng hơn cao; trang nghiêng 10° thu lại cho lọt ô
    assert!(r.width() > r.height());
    let bh = BienHinh::moi(r, bd.xoay, bd.nghieng, true);
    assert!(bh.k < 1.0);
    // Khứ hồi điểm trang gốc → màn → trang gốc
    for p in [egui::pos2(0.2, 0.25), egui::pos2(0.6, 0.5), egui::pos2(0.9, 0.1)] {
        let q = bh.tu_man(bh.ra_man(p));
        assert!((q - p).length() < 1e-4, "{p:?} → {q:?}");
    }
    // Kéo 2 điểm trên màn = 2 góc đối của hình chữ nhật trục của trang gốc → đúng vùng đó
    keo_chuot(&mut h, bh.ra_man(egui::pos2(0.2, 0.25)), bh.ra_man(egui::pos2(0.6, 0.5)));
    let m = man.borrow();
    let z = m.bo.tm.vung.last().expect("vùng xoá chung vừa vẽ");
    assert_eq!((z.loai, z.ap_trang), (LoaiVung::Xoa, ApTrang::TatCa));
    for (g, mong) in [(z.x, 0.2), (z.y, 0.25), (z.rong, 0.4), (z.cao, 0.25)] {
        assert!((g - mong).abs() < 0.01, "{g} ≠ {mong}");
    }
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn crop_ve_khung_giu_roi_di_chuyen_doi_co_va_esc_tra_ve() {
    let (man, mut h, d) = man_goc_dich("crop_khung", 1);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.bat_ve(LoaiVung::Giu);
    }
    h.run_steps(2);
    let r = o_trang_goc(&man, 0);
    let bh = BienHinh::moi(r, 0, 0, true);
    let f = |x: f32, y: f32| bh.ra_man_khung(egui::pos2(x, y));
    let khung = |man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>| {
        let m = man.borrow();
        let g = giu_cua(&m);
        assert_eq!(g.len(), 1, "mỗi trang một khung giữ");
        let k = giu_ti_le(&m, &g[0], 0);
        (k.x, k.y, k.rong, k.cao)
    };
    let gan = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01 && (a.3 - b.3).abs() < 0.01;
    // Vẽ xong tự về chế độ sửa; khung mới được chọn
    keo_chuot(&mut h, f(0.2, 0.2), f(0.8, 0.7));
    assert!(gan(khung(&man), (0.2, 0.2, 0.6, 0.5)), "{:?}", khung(&man));
    assert!(man.borrow().ve.is_none());
    assert_eq!(man.borrow().bo.chon.len(), 1);
    assert!(man.borrow().bd_hien[0].khung.is_some(), "lõi thấy khung cắt của trang");
    // Kéo trong khung = di chuyển
    keo_chuot(&mut h, f(0.5, 0.45), f(0.55, 0.55));
    assert!(gan(khung(&man), (0.25, 0.3, 0.6, 0.5)), "{:?}", khung(&man));
    // Kéo mép phải = đổi cỡ (Frame tự do)
    keo_chuot(&mut h, f(0.85, 0.55), f(0.95, 0.55));
    assert!(gan(khung(&man), (0.25, 0.3, 0.7, 0.5)), "{:?}", khung(&man));
    // Esc giữa lúc kéo trả về như trước lúc kéo
    bat_dau_keo_chuot(&mut h, f(0.5, 0.5));
    h.hover_at(f(0.6, 0.6));
    h.run_steps(2);
    assert!(gan(khung(&man), (0.35, 0.4, 0.7, 0.5)) || khung(&man).0 > 0.25, "đang kéo thì khung dời theo: {:?}", khung(&man));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(gan(khung(&man), (0.25, 0.3, 0.7, 0.5)), "Esc trả khung về: {:?}", khung(&man));
    tha_chuot(&mut h, f(0.6, 0.6));
    assert!(gan(khung(&man), (0.25, 0.3, 0.7, 0.5)));
    // Vẽ khung mới ở cùng trang thay khung cũ (1 khung / trang / mức)
    man.borrow_mut().bat_ve(LoaiVung::Giu);
    h.run_steps(1);
    keo_chuot(&mut h, f(0.1, 0.1), f(0.4, 0.4));
    assert!(gan(khung(&man), (0.1, 0.1, 0.3, 0.3)), "{:?}", khung(&man));
    let _ = std::fs::remove_dir_all(&d);
}

/// Khung giữ trang 0 ra mm (trái, trên, rộng, cao) theo trang đang thấy.
fn khung_giu_mm(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>) -> (f64, f64, f64, f64) {
    let m = man.borrow();
    let g = giu_cua(&m);
    assert_eq!(g.len(), 1, "một khung giữ");
    let k = giu_ti_le(&m, &g[0], 0);
    let kho = m.bo.kho_goc_mm(0);
    (k.x * kho.0, k.y * kho.1, k.rong * kho.0, k.cao * kho.1)
}

fn bam_phim(h: &mut egui_kittest::Harness<'static>, phu: egui::Modifiers, k: egui::Key) {
    h.key_press_modifiers(phu, k);
    h.run_steps(3);
}

#[test]
fn phim_mui_ten_dich_khung_giu_dang_chon_thay_vi_doi_trang_moi_lan_bam_mot_buoc_hoan_tac() {
    let (man, mut h, d) = man_goc_dich("crop_mui_ten", 2);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.bat_ve(LoaiVung::Giu);
    }
    h.run_steps(2);
    let bh = BienHinh::moi(o_trang_goc(&man, 0), 0, 0, true);
    keo_chuot(&mut h, bh.ra_man_khung(egui::pos2(0.2, 0.2)), bh.ra_man_khung(egui::pos2(0.7, 0.7)));
    assert_eq!(man.borrow().bo.chon.len(), 1, "khung vừa vẽ đang chọn");
    let gan = |a: f64, b: f64| (a - b).abs() < 0.01;
    let (x0, y0, w0, h0) = khung_giu_mm(&man);
    // → 1 mm, Shift+↓ 5 mm; trang đang xem không đổi
    bam_phim(&mut h, egui::Modifiers::NONE, egui::Key::ArrowRight);
    let (x, y, w, hh) = khung_giu_mm(&man);
    assert!(gan(x, x0 + 1.0) && gan(y, y0) && gan(w, w0) && gan(hh, h0), "{x} {y} {w} {hh}");
    bam_phim(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    let (x, y, ..) = khung_giu_mm(&man);
    assert!(gan(x, x0 + 1.0) && gan(y, y0 + 5.0));
    assert_eq!(man.borrow().trang, 0, "có khung đang chọn: mũi tên không đổi trang");
    // Alt+→ nở cạnh phải 1 mm, Alt+↑ thu cạnh dưới 1 mm; cạnh trái / trên đứng yên; Alt không đổi file
    bam_phim(&mut h, egui::Modifiers::ALT, egui::Key::ArrowRight);
    let (x1, y1, w1, h1) = khung_giu_mm(&man);
    assert!(gan(x1, x0 + 1.0) && gan(w1, w0 + 1.0) && gan(y1, y0 + 5.0) && gan(h1, h0));
    bam_phim(&mut h, egui::Modifiers::ALT, egui::Key::ArrowUp);
    let (_, y2, _, h2) = khung_giu_mm(&man);
    assert!(gan(y2, y1) && gan(h2, h1 - 1.0));
    // Mỗi lần bấm một bước hoàn tác
    ctrl_z_man(&mut h);
    let (_, _, _, h3) = khung_giu_mm(&man);
    assert!(gan(h3, h1), "Ctrl+Z hoàn tác đúng 1 lần dời cạnh");
    ctrl_z_man(&mut h);
    let (x4, _, w4, _) = khung_giu_mm(&man);
    assert!(gan(x4, x0 + 1.0) && gan(w4, w0));
    // Bỏ chọn: mũi tên lại đổi trang
    man.borrow_mut().bo.chon.clear();
    h.run_steps(2);
    bam_phim(&mut h, egui::Modifiers::NONE, egui::Key::ArrowRight);
    assert_eq!(man.borrow().trang, 1);
    let _ = std::fs::remove_dir_all(&d);
}

fn ctrl_z_man(h: &mut egui_kittest::Harness<'static>) {
    bam_phim(h, egui::Modifiers::COMMAND, egui::Key::Z);
}

#[test]
fn nhap_so_mm_khung_kho_giay_rong_cao_va_khung_tu_do_bon_le_nhom_theo_pham_vi() {
    use crate::chuc_nang::xoa_ghim::core::khung_giu::{khung_sau_dat, KhungGiu, TruongMm};
    let (man, mut h, d) = man_goc_dich("crop_nhap_mm", 2);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.loc_trang = LocTrang::TatCa;
        m.them_khung_giu(KhungGiu::Kho { rong: 150.0, cao: 200.0, lech_x: 0.0, lech_y: 0.0 }, 0);
    }
    cho_anh_trang(&man, &mut h, 0);
    let c = man.borrow().giu_hieu_luc(0).expect("khung chung");
    // Rộng 120 mm: giữ tâm, lưu theo mm, áp cho mọi trang (khung chung)
    assert!(man.borrow_mut().doi_khung_giu(0, c, true, |k, kho| khung_sau_dat(k, kho, TruongMm::Rong, 120.0)));
    for t in 0..2 {
        let m = man.borrow();
        let z = m.bo.lay(m.giu_hieu_luc(t).unwrap()).cloned().unwrap();
        match KhungGiu::tu_vung(&z).unwrap() {
            KhungGiu::Kho { rong, cao, lech_x, .. } => assert!((rong - 120.0).abs() < 0.01 && (cao - 200.0).abs() < 0.01 && lech_x.abs() < 0.01, "{rong} {cao} {lech_x}"),
            k => panic!("{k:?}"),
        }
    }
    // Hoàn tác về 150
    man.borrow_mut().hoan_tac_chinh();
    {
        let m = man.borrow();
        let z = m.bo.lay(m.giu_hieu_luc(0).unwrap()).cloned().unwrap();
        assert!(matches!(KhungGiu::tu_vung(&z), Some(KhungGiu::Kho { rong, .. }) if (rong - 150.0).abs() < 0.01));
    }
    // Khung tự do: gõ lề trái 30 mm, số quá lớn bị kẹp (khung còn tối thiểu), không đổi → false
    man.borrow_mut().bo.xoa(&[c]);
    man.borrow_mut().them_khung_giu(KhungGiu::Le { trai: 10.0, tren: 10.0, phai: 10.0, duoi: 10.0 }, 0);
    let c = man.borrow().giu_hieu_luc(0).expect("khung tự do");
    assert!(man.borrow_mut().doi_khung_giu(0, c, true, |k, kho| khung_sau_dat(k, kho, TruongMm::Trai, 30.0)));
    let (x, _, _, _) = mm_trang(&man, 0);
    assert!((x - 30.0).abs() < 0.01, "{x}");
    assert!(!man.borrow_mut().doi_khung_giu(0, c, true, |k, kho| khung_sau_dat(k, kho, TruongMm::Trai, 30.0)), "số không đổi → không ghi bước");
    assert!(man.borrow_mut().doi_khung_giu(0, c, true, |k, kho| khung_sau_dat(k, kho, TruongMm::Phai, 99999.0)));
    let (x, _, w, _) = mm_trang(&man, 0);
    assert!((x - 30.0).abs() < 0.01 && w < 6.0, "kẹp tối thiểu: x {x} w {w}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Khung giữ có hiệu lực của trang `t`: (trái, trên, rộng, cao) mm theo trang gốc.
fn mm_trang(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, t: u32) -> (f64, f64, f64, f64) {
    let m = man.borrow();
    let z = m.bo.lay(m.giu_hieu_luc(t).expect("trang có khung")).cloned().unwrap();
    let k = giu_ti_le(&m, &z, t);
    let kho = m.bo.kho_goc_mm(t);
    (k.x * kho.0, k.y * kho.1, k.rong * kho.0, k.cao * kho.1)
}

fn dat_khung_le(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, loc: LocTrang, le: f64) {
    use crate::chuc_nang::xoa_ghim::core::khung_giu::KhungGiu;
    let mut m = man.borrow_mut();
    m.loc_trang = loc;
    m.them_khung_giu(KhungGiu::Le { trai: le, tren: le, phai: le, duoi: le }, 0);
}

/// Dời khung đang hiệu lực ở trang `t` bằng độ dời trái 20 mm (như gõ lề trái ở thanh nổi).
fn sua_trai(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, t: u32, mm: f64) -> bool {
    use crate::chuc_nang::xoa_ghim::core::khung_giu::{khung_sau_dat, TruongMm};
    let c = man.borrow().giu_hieu_luc(t).expect("khung");
    // Phạm vi theo bộ lọc trang (chưa chọn vùng nào), như lúc bắt đầu kéo một khung
    man.borrow_mut().bo.chon.clear();
    man.borrow_mut().doi_khung_giu(t, c, true, |k, kho| khung_sau_dat(k, kho, TruongMm::Trai, mm))
}

#[test]
fn trang_chon_chi_sua_trang_dang_sua_tach_ban_rieng_lan_dau_roi_sua_thang_ban_rieng() {
    let (man, mut h, d) = man_goc_dich("crop_trang_chon", 4);
    man.borrow_mut().chon_cong_cu(CongCu::Crop);
    dat_khung_le(&man, LocTrang::TatCa, 10.0);
    {
        let mut m = man.borrow_mut();
        m.loc_trang = LocTrang::TrangChon;
        m.chon_trang.chon_het(4);
    }
    cho_anh_trang(&man, &mut h, 0);
    assert!(sua_trai(&man, 1, 40.0));
    let trai = |t: u32| mm_trang(&man, t).0;
    assert!((trai(1) - 40.0).abs() < 0.01, "trang đang sửa đổi");
    for t in [0, 2, 3] {
        assert!((trai(t) - 10.0).abs() < 0.01, "trang {t} chọn nhưng không sửa: giữ khung chung");
    }
    assert!(man.borrow().bo.co_giu_rieng(1) && !man.borrow().bo.co_giu_rieng(0));
    // Sửa tiếp: đổi thẳng bản riêng, không tạo thêm
    assert!(sua_trai(&man, 1, 50.0));
    assert!((trai(1) - 50.0).abs() < 0.01 && (trai(2) - 10.0).abs() < 0.01);
    assert_eq!(man.borrow().bo.vf.vung.iter().filter(|z| z.loai == LoaiVung::Giu).count(), 1);
    // Khung chung nguyên vẹn
    assert!(man.borrow().bo.tm.vung.iter().any(|z| z.loai == LoaiVung::Giu));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn chan_le_moi_lien_ket_khung_chung_va_khung_rieng_trong_nhom_trang_ngoai_nhom_dung_yen() {
    let (man, mut h, d) = man_goc_dich("crop_nhom", 4);
    man.borrow_mut().chon_cong_cu(CongCu::Crop);
    dat_khung_le(&man, LocTrang::TatCa, 10.0);
    // Hai trang có bản riêng: chỉ số 1 lệch 30 mm, chỉ số 2 lệch 25 mm
    {
        let mut m = man.borrow_mut();
        m.loc_trang = LocTrang::TrangChon;
        m.chon_trang.ve_trang_xem(1);
    }
    cho_anh_trang(&man, &mut h, 0);
    assert!(sua_trai(&man, 1, 30.0));
    {
        man.borrow_mut().chon_trang.ve_trang_xem(2);
    }
    h.run_steps(2);
    assert!(sua_trai(&man, 2, 25.0));
    let trai = |t: u32| mm_trang(&man, t).0;
    assert!((trai(0) - 10.0).abs() < 0.01 && (trai(1) - 30.0).abs() < 0.01 && (trai(2) - 25.0).abs() < 0.01 && (trai(3) - 10.0).abs() < 0.01);
    // Chẵn (chỉ số 1, 3): dời trái +5 mm ở chỉ số 3 (đang dùng khung Mọi) → lập khung Chẵn, bản riêng chỉ số 1 dời cùng,
    // chỉ số 0 / 2 đứng yên
    man.borrow_mut().loc_trang = LocTrang::Chan;
    h.run_steps(2);
    let c = man.borrow().giu_hieu_luc(3).unwrap();
    man.borrow_mut().bo.chon.clear();
    assert!(man.borrow_mut().doi_khung_giu(3, c, true, |k, _| Some(KhungCat { x: k.x + 5.0 / 209.9, ..k })));
    assert!((trai(3) - 15.0).abs() < 0.05, "{}", trai(3));
    assert!((trai(1) - 35.0).abs() < 0.05, "bản riêng của trang chẵn dời cùng, giữ phần lệch: {}", trai(1));
    assert!((trai(0) - 10.0).abs() < 0.01 && (trai(2) - 25.0).abs() < 0.01, "trang lẻ đứng yên");
    // Mọi: mọi khung dời cùng độ dời
    man.borrow_mut().loc_trang = LocTrang::TatCa;
    h.run_steps(2);
    let c = man.borrow().giu_hieu_luc(0).unwrap();
    man.borrow_mut().bo.chon.clear();
    assert!(man.borrow_mut().doi_khung_giu(0, c, true, |k, _| Some(KhungCat { x: k.x + 5.0 / 209.9, ..k })));
    for (t, mong) in [(0, 15.0), (1, 40.0), (2, 30.0), (3, 20.0)] {
        assert!((trai(t) - mong).abs() < 0.1, "trang {t}: {} ≠ {mong}", trai(t));
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trang_thu_nho_bao_khung_cat_mat_noi_dung_chi_khi_da_do_duoc_va_chi_o_crop() {
    use crate::chuc_nang::xoa_ghim::core::khung_giu::KhungGiu;
    let (man, mut h, d) = man_goc_dich("crop_cat_mat", 1);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.them_khung_giu(KhungGiu::Le { trai: 30.0, tren: 30.0, phai: 30.0, duoi: 30.0 }, 0);
    }
    cho_anh_trang(&man, &mut h, 0);
    let bd = man.borrow().bd_hien[0];
    assert!(bd.khung.is_some());
    // Chưa dò được nội dung → không báo
    man.borrow_mut().anh.get_mut(&0).unwrap().noi_dung = None;
    assert!(!man.borrow().cat_mat_noi_dung(0, &bd));
    // Nội dung ra tới sát mép trang, khung chừa lề 30 mm → cắt mất
    man.borrow_mut().anh.get_mut(&0).unwrap().noi_dung = Some(KhungCat { x: 0.02, y: 0.02, rong: 0.96, cao: 0.96 });
    assert!(man.borrow().cat_mat_noi_dung(0, &bd));
    // Nội dung nằm gọn trong khung → không báo
    man.borrow_mut().anh.get_mut(&0).unwrap().noi_dung = Some(KhungCat { x: 0.3, y: 0.3, rong: 0.4, cao: 0.4 });
    assert!(!man.borrow().cat_mat_noi_dung(0, &bd));
    // Chỉ ở Crop
    man.borrow_mut().anh.get_mut(&0).unwrap().noi_dung = Some(KhungCat { x: 0.02, y: 0.02, rong: 0.96, cao: 0.96 });
    man.borrow_mut().chon_cong_cu(CongCu::XoaGhim);
    assert!(!man.borrow().cat_mat_noi_dung(0, &bd));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mot_khung_giu_moi_trang_moi_muc_khung_rieng_thang_khung_chung() {
    let (man, mut h, d) = man_goc_dich("crop_muc", 3);
    let mut m = man.borrow_mut();
    let tat_ca = Muc::Chung(ApTrang::TatCa);
    assert!(m.bo.them_ve((0.1, 0.1, 0.5, 0.5), LoaiVung::Giu, &tat_ca));
    assert!(m.bo.them_ve((0.2, 0.2, 0.4, 0.4), LoaiVung::Giu, &tat_ca));
    assert_eq!(m.bo.tm.vung.iter().filter(|z| z.loai == LoaiVung::Giu).count(), 1, "vẽ lại cùng mức thay khung cũ");
    assert!(m.bo.them_ve((0.3, 0.3, 0.3, 0.3), LoaiVung::Giu, &Muc::Rieng(vec![1])));
    assert!(m.bo.them_ve((0.35, 0.35, 0.3, 0.3), LoaiVung::Giu, &Muc::Rieng(vec![1])));
    assert_eq!(m.bo.vf.vung.iter().filter(|z| z.loai == LoaiVung::Giu).count(), 1);
    // Khung hiệu lực: Trang chọn thắng Mọi trang — đúng khung lõi dùng
    assert_eq!(m.giu_hieu_luc(1), Some((true, 0)));
    assert_eq!(m.giu_hieu_luc(0), Some((false, 0)));
    let (k0, k1) = (m.bo.bien_doi(0).khung.unwrap(), m.bo.bien_doi(1).khung.unwrap());
    assert!((k0.x - 0.2).abs() < 1e-9 && (k1.x - 0.35).abs() < 1e-9);
    drop(m);
    h.run_steps(2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trang_chon_keo_khung_giu_cung_do_doi_cho_cac_trang_chon() {
    let (man, mut h, d) = man_goc_dich("crop_keo_nhom", 4);
    h.run_steps(1);
    let mut m = man.borrow_mut();
    m.chon_cong_cu(CongCu::Crop);
    assert!(m.bo.them_ve((0.2, 0.2, 0.4, 0.4), LoaiVung::Giu, &Muc::Rieng(vec![0, 1, 3])));
    let goc: Vec<(ChonVung, Vung, u32)> = [(0u32, 0usize), (1, 1), (3, 2)].into_iter().map(|(t, i)| ((true, i), m.bo.vf.vung[i].clone(), t)).collect();
    m.bo.chon = goc.iter().map(|g| g.0).collect();
    let canh = Canh::default();
    m.dat_khung_keo(canh, &goc, (0.1, 0.05), false);
    for z in &m.bo.vf.vung {
        assert!((z.x - 0.3).abs() < 1e-9 && (z.y - 0.25).abs() < 1e-9, "mọi trang chọn cùng dời: {z:?}");
    }
    // Trang không chọn (2) không có khung
    assert!(m.bo.bien_doi(2).khung.is_none());
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn frame_khoa_ty_le_kho_giay_shift_bo_khoa_va_hien_ten_kho() {
    let (man, mut h, d) = man_goc_dich("crop_frame", 1);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.kho_cat = KhoCat::A4Doc;
        m.kho_cat_da_ap = KhoCat::A4Doc;
        m.bat_ve(LoaiVung::Giu);
    }
    h.run_steps(2);
    let r = o_trang_goc(&man, 0);
    let bh = BienHinh::moi(r, 0, 0, true);
    let f = |x: f32, y: f32| bh.ra_man_khung(egui::pos2(x, y));
    let ty_vat_ly = |man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>| {
        let m = man.borrow();
        let g = giu_ti_le(&m, &giu_cua(&m)[0], 0);
        let ((w, h), ten) = m.kho_ra_khung(0, g.rong, g.cao);
        (w as f64 / h as f64, ten)
    };
    // Kéo hộp rộng thấp: khoá A4 dọc → khung theo đúng 210:297 (±0,5 %)
    keo_chuot(&mut h, f(0.1, 0.1), f(0.9, 0.4));
    let (ty, _) = ty_vat_ly(&man);
    assert!((ty - 210.0 / 297.0).abs() / (210.0 / 297.0) < 0.005, "{ty}");
    // Khung phủ cả trang A4 (595×842 pt ≈ 210×297 mm) → hiện tên khổ giấy trong ±1 mm
    {
        let mut m = man.borrow_mut();
        m.bo.them_ve((0.0, 0.0, 1.0, 1.0), LoaiVung::Giu, &Muc::Rieng(vec![0]));
    }
    assert_eq!(ty_vat_ly(&man).1, Some("A4"));
    // Shift: bỏ khoá, khung theo đúng hộp kéo
    man.borrow_mut().bat_ve(LoaiVung::Giu);
    h.run_steps(1);
    voi_phim_phu(&mut h, egui::Modifiers::SHIFT, |h| keo_chuot(h, f(0.1, 0.1), f(0.9, 0.4)));
    let m = man.borrow();
    let g = giu_ti_le(&m, &giu_cua(&m)[0], 0);
    assert!((g.rong - 0.8).abs() < 0.01 && (g.cao - 0.3).abs() < 0.01, "{:?}", (g.rong, g.cao));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn frame_a4_doc_theo_chieu_hien_thi_khi_trang_xoay_90() {
    let (man, mut h, d) = man_goc_dich("crop_frame_xoay", 1);
    {
        let mut m = man.borrow_mut();
        m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::TatCa), 90, true);
        m.chon_cong_cu(CongCu::Crop);
        m.kho_cat = KhoCat::A4Doc;
        m.kho_cat_da_ap = KhoCat::A4Doc;
        m.bat_ve(LoaiVung::Giu);
    }
    h.run_steps(2);
    let r = o_trang_goc(&man, 0);
    assert!(r.width() > r.height());
    let bh = BienHinh::moi(r, 0, 0, true);
    keo_chuot(&mut h, bh.ra_man_khung(egui::pos2(0.1, 0.05)), bh.ra_man_khung(egui::pos2(0.9, 0.95)));
    let m = man.borrow();
    let g = giu_ti_le(&m, &giu_cua(&m)[0], 0);
    // Trang đang nằm ngang: khổ A4 dọc đổi chiều theo trang (297 × 210) nên khung rộng / cao ≈ 1 trên trang A4 xoay
    assert!((g.rong / g.cao - 1.0).abs() < 0.01, "{}", g.rong / g.cao);
    let ((w, h2), _) = m.kho_ra_khung(0, g.rong, g.cao);
    assert!((w as f64 / h2 as f64 - 297.0 / 210.0).abs() / (297.0 / 210.0) < 0.01, "{w}×{h2}");
    // Khung phủ cả trang A4 xoay ngang = khổ A4 ngang theo chiều đang hiển thị
    assert_eq!(m.kho_ra_khung(0, 1.0, 1.0).1, Some("A4"));
    drop(m);
    let _ = std::fs::remove_dir_all(&d);
}

/// Dải cắt của mép `v` (vị trí lưu, theo trang gốc) trong vùng chung.
fn dai_cat(man: &std::rc::Rc<std::cell::RefCell<ManXoaGhim>>, v: ViTri) -> Vung {
    man.borrow().bo.tm.vung.iter().find(|z| z.loai == LoaiVung::Cat && z.vi_tri == v).cloned().expect("dải cắt")
}

/// Màn Crop một trang đã bật dải cắt mép `v` (như đang thấy), trang xoay `xoay`; trả về phép biến hình của ô trang.
fn man_dai_cat(ten: &str, v: ViTri, xoay: i16) -> (KhungThu, BienHinh) {
    let (man, mut h, d) = man_goc_dich(ten, 1);
    {
        let mut m = man.borrow_mut();
        if xoay != 0 {
            m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::TatCa), xoay, true);
        }
        m.chon_cong_cu(CongCu::Crop);
        assert!(m.bo.bat_tat(v, true, &Muc::Chung(ApTrang::TatCa), 0));
        m.bo.chon.clear();
    }
    cho_anh_trang(&man, &mut h, 0);
    let bh = BienHinh::moi(o_trang_goc(&man, 0), xoay as u16, 0, true);
    ((man, h, d), bh)
}

#[test]
fn crop_keo_canh_tu_do_cua_dai_mep_doi_do_sau_giu_nguyen_chieu_dai() {
    // (mép, điểm trên cạnh trong của dải theo toạ độ trang gốc ứng với độ sâu d, đọc độ sâu)
    type Diem = fn(f32) -> egui::Pos2;
    let ca: [(ViTri, Diem, fn(&Vung) -> f64); 4] = [
        (ViTri::CanhPhai, |d| egui::pos2(1.0 - d, 0.5), |z| z.rong),
        (ViTri::CanhTrai, |d| egui::pos2(d, 0.5), |z| z.rong),
        (ViTri::CanhTren, |d| egui::pos2(0.5, d), |z| z.cao),
        (ViTri::CanhDuoi, |d| egui::pos2(0.5, 1.0 - d), |z| z.cao),
    ];
    for (v, diem, sau) in ca {
        let ((man, mut h, d), bh) = man_dai_cat(&format!("crop_dai_{v:?}"), v, 0);
        let z0 = dai_cat(&man, v);
        assert!((sau(&z0) - 0.03).abs() < 1e-9);
        keo_chuot(&mut h, bh.ra_man(diem(0.03)), bh.ra_man(diem(0.10)));
        let z = dai_cat(&man, v);
        assert!((sau(&z) - 0.10).abs() < 0.01, "{v:?}: độ sâu theo cạnh tự do: {}", sau(&z));
        let dai_dai = |z: &Vung| if matches!(v, ViTri::CanhTrai | ViTri::CanhPhai) { (z.y, z.cao) } else { (z.x, z.rong) };
        assert_eq!(dai_dai(&z), dai_dai(&z0), "{v:?}: chiều dài gắn cạnh trang không đổi");
        assert_eq!(man.borrow().bo.tm.vung.len(), 1);
        // Kéo quá trang: độ sâu kẹp lại, chừa phần giữ ≥ khung tối thiểu
        keo_chuot(&mut h, bh.ra_man(diem(0.10)), bh.ra_man(diem(1.5)));
        let z = dai_cat(&man, v);
        assert!(sau(&z) <= 1.0 - 0.02 + 1e-9 && sau(&z) > 0.5, "{v:?}: kẹp trong trang: {}", sau(&z));
        // Kéo ngược về mép: độ sâu tối thiểu > 0
        keo_chuot(&mut h, bh.ra_man(diem(sau(&z) as f32)), bh.ra_man(diem(0.0)));
        let z = dai_cat(&man, v);
        assert!(sau(&z) > 0.0 && sau(&z) < 0.02, "{v:?}: độ sâu tối thiểu: {}", sau(&z));
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn crop_keo_than_va_mep_gan_trang_cua_dai_khong_doi_dai_cat() {
    let ((man, mut h, d), bh) = man_dai_cat("crop_dai_than", ViTri::CanhPhai, 0);
    // Dải đủ dày để thân tách khỏi cạnh tự do trên màn
    man.borrow_mut().bo.tm.vung[0].rong = 0.2;
    man.borrow_mut().bo.chon.clear();
    h.run_steps(2);
    let z0 = dai_cat(&man, ViTri::CanhPhai);
    // Thân dải, mép gắn cạnh trang, hai đầu dài của dải
    for (a, b) in [((0.9, 0.5), (0.5, 0.5)), ((0.999, 0.5), (0.5, 0.5)), ((0.9, 0.3), (0.9, 0.7)), ((0.9, 0.002), (0.5, 0.4))] {
        keo_chuot(&mut h, bh.ra_man(egui::pos2(a.0, a.1)), bh.ra_man(egui::pos2(b.0, b.1)));
        assert_eq!(dai_cat(&man, ViTri::CanhPhai), z0, "kéo từ {a:?} không đổi dải");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn crop_keo_canh_tu_do_cua_dai_dung_khi_trang_xoay_90() {
    // Mép phải đang thấy ở trang xoay 90° là cạnh trên của trang gốc
    let ((man, mut h, d), bh) = man_dai_cat("crop_dai_xoay", ViTri::CanhPhai, 90);
    let z0 = dai_cat(&man, ViTri::CanhTren);
    assert!((z0.cao - 0.03).abs() < 1e-9);
    // Cạnh tự do đang thấy nằm bên trái dải: kéo trên màn sang trái 6 % chiều rộng đang thấy
    let (a, b) = (bh.ra_man(egui::pos2(0.5, 0.03)), bh.ra_man(egui::pos2(0.5, 0.09)));
    assert!(b.x < a.x && (a.y - b.y).abs() < 1.0, "cạnh tự do kéo ngang trên màn");
    keo_chuot(&mut h, a, b);
    let z = dai_cat(&man, ViTri::CanhTren);
    assert!((z.cao - 0.09).abs() < 0.01, "{}", z.cao);
    assert_eq!((z.x, z.rong), (z0.x, z0.rong), "chiều dài gắn cạnh không đổi");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn crop_keo_dai_mep_hoan_tac_va_bo_qua_khi_co_khung_giu() {
    let ((man, mut h, d), bh) = man_dai_cat("crop_dai_hoan_tac", ViTri::CanhPhai, 0);
    keo_chuot(&mut h, bh.ra_man(egui::pos2(0.97, 0.5)), bh.ra_man(egui::pos2(0.9, 0.5)));
    assert!((dai_cat(&man, ViTri::CanhPhai).rong - 0.10).abs() < 0.01);
    assert!(man.borrow_mut().bo.hoan_tac());
    assert!((dai_cat(&man, ViTri::CanhPhai).rong - 0.03).abs() < 1e-9, "hoàn tác 1 lần trả độ sâu cũ");
    // Có khung giữ thắng dải: không kéo dải nữa
    assert!(man.borrow_mut().bo.them_ve((0.1, 0.1, 0.7, 0.7), LoaiVung::Giu, &Muc::Chung(ApTrang::TatCa)));
    h.run_steps(2);
    keo_chuot(&mut h, bh.ra_man(egui::pos2(0.97, 0.9)), bh.ra_man(egui::pos2(0.9, 0.9)));
    assert!((dai_cat(&man, ViTri::CanhPhai).rong - 0.03).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn lop_phu_cat_chi_hien_o_crop_khong_hien_o_xoa_ghim() {
    let (man, mut h, d) = man_goc_dich("lop_cong_cu", 2);
    {
        let mut m = man.borrow_mut();
        assert!(m.bo.bat_tat(ViTri::CanhTrai, true, &Muc::Chung(ApTrang::TatCa), 0));
        assert!(m.bo.them_ve((0.4, 0.4, 0.2, 0.2), LoaiVung::Xoa, &Muc::Chung(ApTrang::TatCa)));
        assert!(m.bo.them_ve((0.1, 0.1, 0.8, 0.8), LoaiVung::Giu, &Muc::Rieng(vec![0])));
        m.bo.chon.clear();
    }
    cho_anh_trang(&man, &mut h, 0);
    // Xóa ghim: không phủ hồng, chỉ thấy vùng xoá
    assert_eq!(dem_phu_hong(&h), 0, "không phủ phần cắt ở công cụ Xóa ghim");
    {
        let m = man.borrow();
        let hien = m.vung_hien(0);
        assert!(hien.iter().all(|c| !m.bo.lay(*c).unwrap().loai.la_cat()) && hien.len() == 1);
        // Khung giữ (đứng sau trong danh sách riêng) không che vùng xoá khi bấm chọn ở Xóa ghim
        let chon = m.tim_hien(0, (297, 421), (595, 842), 72.0).and_then(|c| m.bo.lay(c).map(|z| z.loai));
        assert_eq!(chon, Some(LoaiVung::Xoa));
    }
    // Crop: dải mép + ngoài khung giữ phủ hồng; vùng xoá ẩn
    man.borrow_mut().chon_cong_cu(CongCu::Crop);
    h.run_steps(2);
    assert!(dem_phu_hong(&h) > 0, "phần bị cắt phủ hồng ở Crop");
    {
        let m = man.borrow();
        let hien = m.vung_hien(0);
        assert!(hien.iter().all(|c| m.bo.lay(*c).unwrap().loai.la_cat()) && hien.len() == 2);
        let chon = m.tim_hien(0, (297, 421), (595, 842), 72.0).and_then(|c| m.bo.lay(c).map(|z| z.loai));
        assert_eq!(chon, Some(LoaiVung::Giu));
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn dong_trang_thai_khop_giai_trang_gom_xoay_chung_va_trang_chon_de() {
    let (man, mut h, d) = man_goc_dich("dong_tt", 3);
    cho_thong_tin(&mut man.borrow_mut());
    {
        let mut m = man.borrow_mut();
        assert!(m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::TatCa), 90, true));
        // Trang chọn: trang 2 xoay 180° đè xoay chung 90°, thêm nghiêng −3,5° và 1 khung giữ
        assert!(m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![1]), 180, true));
        assert!(m.bo.dat_nghieng(&Muc::Rieng(vec![1]), -35, true));
        assert!(m.bo.them_ve((0.0, 0.0, 0.5, 1.0), LoaiVung::Giu, &Muc::Rieng(vec![1])));
        m.bo.chon.clear();
    }
    h.run_steps(2);
    let chu_0 = man.borrow_mut().chu_trang_thai();
    assert_eq!(chu_0, "Tr.1: 90° · nghiêng 0,0° · 297×210 mm | 0 vùng chung · 1 riêng | Chạy: 3 xoay · 1 nghiêng · 1 cắt");
    man.borrow_mut().trang = 1;
    let chu_1 = man.borrow_mut().chu_trang_thai();
    // Trang 2: 180° (đè 90°), nghiêng −3,5°, khung nửa bề ngang → 105 × 297 mm
    assert_eq!(chu_1, "Tr.2: 180° · nghiêng −3,5° · 105×297 mm | 0 vùng chung · 1 riêng | Chạy: 3 xoay · 1 nghiêng · 1 cắt");
    // Hàm tạo chuỗi: khớp từng trường của biến đổi trang
    let bd = man.borrow().bo.bien_doi(1);
    assert_eq!(khung_trang::chu_trang_thai(2, &bd, (105, 297), (0, 1), (3, 1, 1)), chu_1);
    // Dòng này hiện thật ở thanh đáy (1 dòng)
    man.borrow_mut().trang = 0;
    h.run_steps(2);
    use egui_kittest::kittest::Queryable;
    h.get_by_label(&chu_0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn dau_x_o_tieu_de_goc_dong_dau_vao_ve_man_dau_co_goi_y_dong() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_goc_dich("dong_x", 1);
    assert!(man.borrow().thu_muc.is_some());
    // Tiêu đề Đích: "Đích: " + đường dẫn
    let dich = man.borrow().ds[0].1.display().to_string();
    h.get_by_label(&format!("Đích: {dich}"));
    h.get_by_label("Đóng thư mục đang mở").click();
    h.run_steps(3);
    assert!(man.borrow().thu_muc.is_none(), "× đóng đầu vào → màn đầu");
    assert!(man.borrow().kho_trang.is_empty());
    // Màn đầu: nút mở thư mục / file PDF, cách làm; không còn thanh công cụ
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Mở thư mục");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Mở file PDF");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
    assert!(h.query_by_label("Crop").is_none(), "màn đầu không có thanh công cụ");
    assert!(h.query_by_label("Đóng thư mục đang mở").is_none(), "chưa mở gì thì không có ×");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trang_thu_nho_theo_xoay_va_cat_nhu_dich() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_goc_dich("nho_xoay", 2);
    h.run_steps(3);
    let cao_o = |h: &egui_kittest::Harness<'static>, n: u32| h.get_by_label(&format!("Trang thu nhỏ {n}")).rect().height();
    let (c0, c1) = (cao_o(&h, 1), cao_o(&h, 2));
    assert!((c0 - c1).abs() < 0.5);
    // Xoay 90° trang 1: ảnh nhỏ nằm ngang → thấp hơn
    man.borrow_mut().bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![0]), 90, true);
    h.run_steps(3);
    let (x0, x1) = (cao_o(&h, 1), cao_o(&h, 2));
    assert!(x0 < c0 * 0.7 && (x1 - c1).abs() < 0.5, "{x0} < {c0}");
    // Cắt nửa chiều cao trang 2: ảnh nhỏ thấp đi theo khổ ra
    man.borrow_mut().bo.them_ve((0.0, 0.0, 1.0, 0.5), LoaiVung::Giu, &Muc::Rieng(vec![1]));
    h.run_steps(3);
    assert!(cao_o(&h, 2) < c1 * 0.7);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn khung_hinh_voi_800_vung_tren_file_200_trang_duoi_16_ms() {
    let (man, mut h, d) = man_goc_dich("tai_800", 200);
    cho_thong_tin(&mut man.borrow_mut());
    {
        let mut m = man.borrow_mut();
        let mau = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Xoa, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.1, rong: 0.1, cao: 0.1, rong_px: 0, cao_px: 0, muc: 52 };
        let cat = Vung { loai: LoaiVung::Giu, ..mau.clone() };
        for t in 0..200u32 {
            for k in 0..3 {
                m.bo.vf.vung.push(Vung { ap_trang: ApTrang::MotTrang(t), x: 0.1 + 0.2 * k as f64, ..mau.clone() });
            }
            m.bo.vf.vung.push(Vung { ap_trang: ApTrang::MotTrang(t), ..cat.clone() });
        }
        m.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::Le), 90, true);
        m.bo.dat_nghieng(&Muc::Chung(ApTrang::Chan), 25, true);
        assert_eq!(m.bo.vf.vung.len(), 800);
    }
    h.run_steps(5);
    // Khung hình ổn định (không có việc nền): lấy khung nhanh nhất trong 30 khung
    let nhanh = (0..30)
        .map(|_| {
            let t0 = std::time::Instant::now();
            h.step();
            t0.elapsed()
        })
        .min()
        .unwrap();
    assert!(nhanh < Duration::from_millis(16), "khung hình {nhanh:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn chi_xin_lai_anh_dich_khi_dung_keo_thanh_nghieng() {
    let (man, mut h, d) = man_goc_dich("cho_keo", 1);
    cho_anh_trang(&man, &mut h, 0);
    assert!(man.borrow().cho_anh.is_empty());
    // Giữ nút chuột ở chỗ trống (thanh nghiêng chỉ coi là "đang kéo" khi chuột còn nhấn)
    h.drag_at(egui::pos2(2.0, 2.0));
    h.run_steps(1);
    {
        // Đang giữ thanh nghiêng: đổi nghiêng không xin ảnh mới ngay (Gốc quay ở GPU), Đích chờ 150 ms
        let mut m = man.borrow_mut();
        m.nghieng_moi_keo = true;
        m.bo.dat_nghieng(&Muc::Chung(ApTrang::TatCa), 60, false);
    }
    // Đúng 1 khung hình: mã mới được ghi giờ ở khung này, nên còn nguyên 150 ms chờ. Bước thứ hai đo theo đồng hồ thật,
    // khi máy tải nặng (nhiều test chạy song song) 1 khung hình hơn 150 ms thì hết chờ và test chập chờn.
    h.step();
    assert!(man.borrow().cho_anh.is_empty(), "chưa xin ảnh khi còn đang kéo");
    assert_eq!(man.borrow().bd_hien[0].nghieng, 60, "Gốc đã nghiêng ngay");
    std::thread::sleep(Duration::from_millis(200));
    h.run_steps(2);
    assert!(!man.borrow().cho_anh.is_empty() || man.borrow().anh.get(&0).is_some_and(|a| a.ma == man.borrow().cau_hinh_xem().1), "dừng đủ lâu thì xin ảnh Đích mới");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn thanh_noi_hien_kho_ra_cua_khung_giu_va_muc_xoa_cua_vung_xoa_dau_x_xoa_vung() {
    use egui_kittest::kittest::Queryable;
    let (man, mut h, d) = man_goc_dich("thanh_noi", 1);
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::Crop);
        m.bat_ve(LoaiVung::Giu);
    }
    h.run_steps(2);
    let bh = BienHinh::moi(o_trang_goc(&man, 0), 0, 0, true);
    keo_chuot(&mut h, bh.ra_man_khung(egui::pos2(0.1, 0.1)), bh.ra_man_khung(egui::pos2(0.6, 0.8)));
    // Khung vừa vẽ đang chọn: thanh nổi có phạm vi và khổ ra (mm) của trang sau cắt
    h.run_steps(3);
    assert_eq!(man.borrow().bo.chon.len(), 1, "khung vừa vẽ đang chọn");
    h.get_by_label_contains("Khổ ra ≈");
    h.get_by_label_contains("trang 1");
    // ✕ xoá khung
    h.get_by_label("Xoá vùng").click();
    h.run_steps(3);
    assert!(giu_cua(&man.borrow()).is_empty());
    // Vùng xoá vẽ tay: thanh nổi có thanh Mức xoá
    {
        let mut m = man.borrow_mut();
        m.chon_cong_cu(CongCu::XoaGhim);
        assert!(m.bo.them_ve((0.2, 0.2, 0.3, 0.3), LoaiVung::Xoa, &Muc::Chung(ApTrang::TatCa)));
    }
    cho_anh_trang(&man, &mut h, 0);
    h.get_by_label("Mức xoá");
    let _ = std::fs::remove_dir_all(&d);
}


// ===================================================================================================================
// Scan hướng, bộ lọc Nghi trắng / Nghi xoay, phóng to
// ===================================================================================================================

mod nghi {
    use super::luoi_trang::{khoa, rect_nut_to};
    use super::loc_trang::BoLoc;
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, NhanDuyet};
    use crate::chuc_nang::xoa_ghim::core::nghieng::mau;
    use crate::chung::pdf::cache_trang::TrangCache;
    use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
    use crate::chung::phan_tich::dung_luong::ThongTinTrang;
    use crate::chung::phan_tich::huong_trang::PhanBoHuong;
    use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;
    use egui_kittest::kittest::Queryable;

    pub(super) type Man = std::rc::Rc<std::cell::RefCell<ManXoaGhim>>;
    pub(super) type Khung = egui_kittest::Harness<'static>;

    /// Cần xoay 270° theo kim đồng hồ với độ tin cậy cao (chỉ số k = góc / 90).
    const XOAY_270: [f32; 4] = [0.02, 0.01, 0.02, 0.95];

    fn trang(dam: f32, huong: Option<[f32; 4]>) -> TrangCache {
        TrangCache {
            thong_tin: ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 },
            ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: huong.map(|t| PhanBoHuong { tang_1: t, tang_2: None }) }),
            trang_thai: 0,
        }
    }

    pub(super) fn id_cua(p: &Path) -> crate::chung::kho::Id {
        crate::chung::kho::ids_cua(&[p.to_path_buf()])[0].expect("id nội dung")
    }

    /// Thư mục `files` file 4 trang đã có kết quả quét: trang 0 nghi trắng, trang 1 nội dung, trang 2 nghi xoay 270°, trang 3 nghi trắng.
    pub(super) fn thu_muc_da_quet(ten: &str, files: &[&str]) -> PathBuf {
        let ds: Vec<(&str, usize)> = files.iter().map(|f| (*f, 4)).collect();
        let d = thu_muc_mau(ten, &ds);
        for f in files {
            kho_xg::ghi_quet(&mut kho_xg::kho(), id_cua(&d.join(f)), &[trang(0.004, None), trang(0.3, None), trang(0.3, Some(XOAY_270)), trang(0.02, None)]);
        }
        d
    }

    /// Như `khung_thu` nhưng mỗi khung hình chỉ 0,05 giây — 2 lần nhấn liên tiếp nằm trong ngưỡng bấm đúp.
    pub(super) fn khung_nhanh(man: ManXoaGhim, rong: f32, cao: f32) -> (Man, Khung) {
        let man = std::rc::Rc::new(std::cell::RefCell::new(man));
        let m2 = man.clone();
        let mut da_cai = false;
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_step_dt(0.05).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
        });
        (man, h)
    }

    /// Chạy khung hình tới khi `dk` đúng (luồng nền đọc dữ liệu / quét).
    pub(super) fn cho_den(man: &Man, h: &mut Khung, mo_ta: &str, dk: impl Fn(&ManXoaGhim) -> bool) {
        for _ in 0..800 {
            h.run_steps(1);
            if dk(&man.borrow()) {
                h.run_steps(2);
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        panic!("không đạt: {mo_ta}");
    }

    /// Mở thư mục, chờ biết số trang + dữ liệu Nghi.
    pub(super) fn man_nghi(d: &Path, so_trang: usize) -> (Man, Khung) {
        let mut man = man_khong_but();
        man.mo_thu_muc(d.to_path_buf());
        man.ty_le = TyLe::CoDinh(0.5);
        let (man, mut h) = khung_nhanh(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, so_trang);
        cho_den(&man, &mut h, "dữ liệu Nghi đã đọc", |m| m.loc_nhan.da_quet);
        (man, h)
    }

    fn nhan_chuot(h: &mut Khung, p: egui::Pos2, nhan: bool) {
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: nhan, modifiers: egui::Modifiers::NONE });
    }

    /// 2 lần bấm nhanh liền nhau (nhấn, thả, nhấn, thả) tại `p`.
    pub(super) fn bam_dup(h: &mut Khung, p: egui::Pos2) {
        h.hover_at(p);
        h.run_steps(2);
        for _ in 0..2 {
            nhan_chuot(h, p, true);
            nhan_chuot(h, p, false);
        }
        h.run_steps(3);
    }

    fn bam_don(h: &mut Khung, p: egui::Pos2) {
        h.hover_at(p);
        h.run_steps(2);
        nhan_chuot(h, p, true);
        nhan_chuot(h, p, false);
        h.run_steps(3);
    }

    pub(super) fn phim(h: &mut Khung, k: egui::Key) {
        h.key_press(k);
        h.run_steps(3);
    }

    pub(super) fn dem(man: &Man) -> (usize, usize) {
        man.borrow().loc_nhan.dem()
    }

    pub(super) fn duyet_cua(d: &Path, ten: &str, trang: u32) -> Option<crate::chuc_nang::xoa_ghim::core::kho::DuyetTrang> {
        kho_xg::doc_duyet(&mut kho_xg::kho(), id_cua(&d.join(ten))).and_then(|f| f.trang.get(&trang).copied())
    }

    /// PDF 4 trang thật: chữ thẳng, chữ /Rotate 90 (cần xoay 270°), trang trống, trang chỉ có 1 dấu chấm.
    fn pdf_scan(p: &Path) {
        mau::ghi_pdf(p, &[(mau::noi_dung_chu(0.0), 0), (mau::noi_dung_chu(0.0), 90), (String::new(), 0), ("BT /F1 8 Tf 72 720 Td (.) Tj ET".to_string(), 0)]);
    }

    #[test]
    fn scan_tu_chon_nghi_trang_duyet_het_roi_nghi_xoay_xac_nhan_dem_giam_hoan_tac() {
        let d = std::env::temp_dir().join(format!("dema4_man_xg_nghi_e2e_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["a.pdf", "b.pdf"] {
            pdf_scan(&d.join(f));
        }
        let mut man = man_khong_but();
        man.mo_thu_muc(d.clone());
        let (man, mut h) = khung_nhanh(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, 4);
        cho_den(&man, &mut h, "đọc xong số trang các file", |m| m.thong_tin.iter().all(Option::is_some));
        assert!(!man.borrow().loc_nhan.da_quet, "chưa Scan hướng: mục Nghi mờ");
        // Bấm Scan hướng: hộp tiến độ, rồi "Xong: …" và tự chuyển sang Nghi trắng
        h.get_by_label("Scan hướng").click();
        h.run_steps(5);
        assert!(man.borrow().loc_nghi.dang_quet());
        h.get_by_label("Scan hướng: đang phân tích trang (hướng, trang trắng)…");
        cho_den(&man, &mut h, "quét xong", |m| m.loc_nghi.quet_xong());
        h.get_by_label("✓ Xong: 4 trang Nghi trắng · 2 trang Nghi xoay");
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::NghiTrang, "Nghi trắng trước");
        assert_eq!(dem(&man), (4, 2));
        h.get_by_label("Đóng").click();
        h.run_steps(3);
        assert!(h.query_by_label("✓ Xong: 4 trang Nghi trắng · 2 trang Nghi xoay").is_none());
        let sau_ghi = |ten: &str| id_cua(&d.join(ten));
        let (id_a, id_b) = (sau_ghi("a.pdf"), sau_ghi("b.pdf"));
        // Nghi trắng: trang đầu chọn sẵn, bấm B rồi Enter → Trắng, sang trang kế
        assert_eq!(man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect::<Vec<_>>(), vec![(0, 2)]);
        h.get_by_label_contains("Trang a.3 gán nhãn:");
        phim(&mut h, egui::Key::B);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).0, 3);
        assert_eq!(kho_xg::doc_duyet(&mut kho_xg::kho(), id_a).unwrap().trang[&2].nhan, Some(NhanDuyet::Trang));
        assert_eq!(man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect::<Vec<_>>(), vec![(0, 3)]);
        // C rồi Enter → Nội dung (không bỏ), sang file kế
        phim(&mut h, egui::Key::C);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).0, 2);
        assert_eq!(kho_xg::doc_duyet(&mut kho_xg::kho(), id_a).unwrap().trang[&3].nhan, Some(NhanDuyet::NoiDung));
        assert_eq!(man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect::<Vec<_>>(), vec![(1, 2)]);
        // Sau mỗi trang nhãn về mặc định Trắng: Enter, Enter
        phim(&mut h, egui::Key::Enter);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man), (0, 2));
        assert_eq!(duyet_cua(&d, "b.pdf", 2).unwrap().nhan, Some(NhanDuyet::Trang));
        h.get_by_label("Không còn trang Nghi trắng ✓");
        // Sang Nghi xoay bằng tab lọc
        h.get_by_label("Nghi trắng (0)").click();
        h.run_steps(3);
        h.get_by_label_contains("Nghi xoay (2)").click();
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::NghiXoay);
        assert_eq!(man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect::<Vec<_>>(), vec![(0, 1)]);
        h.get_by_label_contains("1. Xoay thử (Enter)");
        phim(&mut h, egui::Key::Enter); // 1. Xoay thử: xoay theo đề xuất, trang còn trong bộ lọc
        assert_eq!(dem(&man).1, 2);
        assert!(man.borrow().bo.vf.thao_tac.iter().any(|t| t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(1) && t.gia_tri == 270), "{:?}", man.borrow().bo.vf.thao_tac);
        h.get_by_label_contains("2. Đúng rồi, tiếp (Enter)");
        phim(&mut h, egui::Key::Enter); // 2. Đúng rồi, tiếp
        assert_eq!(dem(&man).1, 1);
        assert!(kho_xg::doc_duyet(&mut kho_xg::kho(), id_a).unwrap().trang[&1].xac_nhan_xoay);
        assert_eq!(man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect::<Vec<_>>(), vec![(1, 1)]);
        phim(&mut h, egui::Key::Enter);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man), (0, 0));
        h.get_by_label("Không còn trang Nghi xoay ✓");
        assert!(kho_xg::doc_vung_file(&mut kho_xg::kho(), id_b).unwrap().thao_tac.iter().any(|t| t.ap_trang == ApTrang::MotTrang(1) && t.gia_tri == 270), "file không đang xem ghi xoay riêng vào kho");
        // Ctrl+Z hoàn tác lần xác nhận cuối: trang quay lại Nghi xoay (đã xoay thử, chưa xác nhận)
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(4);
        assert_eq!(dem(&man).1, 1);
        assert!(!kho_xg::doc_duyet(&mut kho_xg::kho(), id_b).is_some_and(|f| f.trang.get(&1).is_some_and(|t| t.xac_nhan_xoay)));
        // Scan lại: file đã tick có nhãn tay nên hỏi; đồng ý thì phân tích lại cả 8 trang, nhãn cũ mất
        man.borrow_mut().dat_loc(BoLoc::TatCa);
        h.run_steps(3);
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        h.get_by_label("Scan hướng lại từ đầu?");
        h.get_by_label("Phân tích lại").click();
        h.run_steps(3);
        cho_den(&man, &mut h, "quét lại xong", |m| m.loc_nghi.quet_xong());
        let tien = man.borrow().loc_nghi.quet.as_ref().unwrap().tien.clone();
        assert_eq!((tien.da_quet, tien.tong_trang, tien.dung_lai), (8, 8, 0), "{tien:?}");
        assert_eq!(dem(&man), (4, 2), "nhãn đã bỏ nên Nghi hiện lại đủ");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chon_nhieu_trang_ap_tat_ca_cung_luc_va_hoan_tac_ca_loat() {
        let d = thu_muc_da_quet("nghi_nhieu", &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        h.run_steps(3);
        assert_eq!(dem(&man), (4, 2));
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(3);
        h.get_by_label_contains("4 trang gán nhãn:");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).0, 0, "áp cho mọi trang đang chọn");
        for f in ["a.pdf", "b.pdf"] {
            assert_eq!((duyet_cua(&d, f, 0).unwrap().nhan, duyet_cua(&d, f, 3).unwrap().nhan), (Some(NhanDuyet::Trang), Some(NhanDuyet::Trang)));
        }
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(4);
        assert_eq!(dem(&man).0, 4, "hoàn tác trả cả 4 trang về Nghi trắng");
        assert!(duyet_cua(&d, "a.pdf", 0).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bam_dup_tu_nhan_mo_phong_to_o_anh_nho_trang_goc_nut_va_space_dong_bang_esc() {
        let d = thu_muc_da_quet("nghi_dup", &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        cho_anh_trang(&man, &mut h, 0);
        let la_mo = |man: &Man| man.borrow().phong_to.is_some();
        // Trang Gốc
        let goc = o_trang_goc(&man, 0).center();
        bam_dup(&mut h, goc);
        assert!(la_mo(&man), "bấm đúp trang Gốc");
        h.get_by_label("a.1");
        phim(&mut h, egui::Key::ArrowRight);
        h.get_by_label("a.2");
        phim(&mut h, egui::Key::Escape);
        // Nút ⤢ góc trang Gốc khi rê chuột (← → trong hộp đã đưa màn chính sang trang 2: về trang 1)
        man.borrow_mut().sang_trang(0);
        h.run_steps(4);
        let o = o_trang_goc(&man, 0);
        h.hover_at(o.center());
        h.run_steps(2);
        let nut = egui::Rect::from_center_size(o.right_top() + egui::vec2(-16.0, 16.0), egui::vec2(22.0, 22.0)).center();
        bam_don(&mut h, nut);
        assert!(la_mo(&man), "nút ⤢");
        phim(&mut h, egui::Key::Escape);
        // Space: trang đang xem
        phim(&mut h, egui::Key::Space);
        assert!(la_mo(&man), "Space");
        phim(&mut h, egui::Key::Escape);
        // Ảnh nhỏ ở cột trang thu nhỏ
        let nho = h.get_by_label("Trang thu nhỏ 2").rect().center();
        bam_dup(&mut h, nho);
        assert!(la_mo(&man), "bấm đúp ảnh nhỏ");
        h.get_by_label("a.2");
        phim(&mut h, egui::Key::Escape);
        assert!(!la_mo(&man), "Esc đóng");
        man.borrow_mut().sang_trang(0);
        h.run_steps(4);
        let goc = o_trang_goc(&man, 0).center();
        // 2 lần nhấn cách xa hơn 6 px hoặc quá 400 ms không phải bấm đúp
        h.hover_at(goc);
        h.run_steps(2);
        nhan_chuot(&mut h, goc, true);
        nhan_chuot(&mut h, goc, false);
        nhan_chuot(&mut h, goc + egui::vec2(14.0, 0.0), true);
        nhan_chuot(&mut h, goc + egui::vec2(14.0, 0.0), false);
        h.run_steps(3);
        assert!(!la_mo(&man), "lệch quá 6 px");
        // Lưới Nghi: bấm đúp ô, ⤢, ← → trong bộ lọc, Esc
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        cho_den(&man, &mut h, "lưới Nghi đã vẽ", |m| !m.loc_nghi.o_man.is_empty());
        let (k0, o0) = man.borrow().loc_nghi.o_man[0];
        bam_dup(&mut h, o0.center() - egui::vec2(0.0, 20.0));
        assert!(la_mo(&man), "bấm đúp ô lưới");
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(k0));
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.i), Some(0));
        phim(&mut h, egui::Key::ArrowRight);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 3)), "← → đi theo danh sách của bộ lọc");
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.i), Some(1));
        phim(&mut h, egui::Key::Escape);
        assert!(!la_mo(&man));
        let co = man.borrow().loc_nghi.co_anh;
        let (k1, o1) = man.borrow().loc_nghi.o_man[1];
        h.hover_at(o1.center());
        h.run_steps(2);
        bam_don(&mut h, rect_nut_to(o1, co).center());
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(k1), "nút ⤢ của ô");
        phim(&mut h, egui::Key::Escape);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bam_cham_hai_lan_nhan_cach_nhau_qua_400ms_khong_phai_bam_dup() {
        let d = thu_muc_da_quet("nghi_cham", &["a.pdf"]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        let (man, mut h) = khung_thu(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, 4);
        let nho = h.get_by_label("Trang thu nhỏ 2").rect().center();
        // Mỗi sự kiện chạy 1 khung hình 0,25 giây: nhấn → thả → nhấn cách nhau 0,5 giây
        bam_dup(&mut h, nho);
        assert!(man.borrow().phong_to.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phong_to_o_tat_ca_xoay_r_va_hop_nghi_duyet_trong_hop_sang_trang_ke() {
        let d = thu_muc_da_quet("nghi_hop", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        // Tất cả: R xoay trang đang xem ngay trong hộp
        phim(&mut h, egui::Key::Space);
        assert!(man.borrow().phong_to.is_some());
        phim(&mut h, egui::Key::R);
        assert_eq!(man.borrow().bo.bien_doi(0).xoay, 90);
        phim(&mut h, egui::Key::Escape);
        // Nghi trắng: thanh hỏi trong hộp, Enter áp rồi hộp sang trang kế; hết trang → đóng hộp
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        cho_den(&man, &mut h, "lưới Nghi", |m| !m.loc_nghi.o_man.is_empty());
        phim(&mut h, egui::Key::Space);
        assert!(h.query_all_by_label_contains("Trang a.1 gán nhãn:").count() >= 2, "thanh hỏi ở lưới và trong hộp");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 3)));
        phim(&mut h, egui::Key::Enter);
        assert!(man.borrow().phong_to.is_none(), "hết trang nghi trắng → đóng hộp");
        assert_eq!(dem(&man).0, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn yeu_cau_duyet_tu_hop_chan_chuyen_bo_loc() {
        use super::hop_thuc_hien::YeuCauDuyet;
        let d = thu_muc_da_quet("nghi_yeu_cau", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        man.borrow_mut().yeu_cau_duyet = Some(YeuCauDuyet::NghiXoay);
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::NghiXoay);
        assert!(man.borrow().yeu_cau_duyet.is_none(), "đã lấy yêu cầu");
        man.borrow_mut().yeu_cau_duyet = Some(YeuCauDuyet::NghiTrang);
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::NghiTrang);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tab_loc_co_trang_va_vach_ngan_trang_mo_khi_chua_co_b() {
        let d = thu_muc_mau("nghi_tab", &[("a.pdf", 2), ("b.pdf", 2)]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        let (man, mut h) = khung_thu(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, 2);
        h.get_by_label("Tất cả (1/2)");
        assert!(h.query_by_label("(1/2)").is_none(), "bỏ bộ đếm (x/y) riêng cạnh ◂ ▸");
        assert!(!man.borrow().loc_nhan.da_quet);
        h.get_by_label("Tất cả (1/2)").click();
        h.run_steps(3);
        let y = |h: &Khung, t: &str| h.get_by_label_contains(t).rect().top();
        h.get_by_label("Trắng (0)");
        h.get_by_label_contains("Nghi trắng (0)");
        h.get_by_label_contains("Nghi xoay (0)");
        assert!(y(&h, "Trắng (0)") < y(&h, "Nghi trắng (0)") && y(&h, "Nghi trắng (0)") < y(&h, "Nghi xoay (0)"), "thứ tự Trắng · Nghi trắng · Nghi xoay");
        // Chưa có B / chưa quét: chọn mục không đổi bộ lọc
        h.get_by_label("Trắng (0)").click();
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::TatCa);
        if h.query_by_label_contains("Nghi trắng (0)").is_none() {
            h.get_by_label("Tất cả (1/2)").click();
            h.run_steps(3);
        }
        h.get_by_label_contains("Nghi trắng (0)").click();
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::TatCa);
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ===================================================================================================================
// Bộ lọc Trắng: tab, lưới, hộp phóng to, hoàn tác theo nhóm
// ===================================================================================================================

mod loc_trang_b {
    use super::loc_trang::BoLoc;
    use super::luoi_trang::khoa;
    use super::nghi::{bam_dup, cho_den, duyet_cua, khung_nhanh, man_nghi, phim, thu_muc_da_quet, Khung, Man};
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
    use egui_kittest::kittest::Queryable;

    fn gan_b(man: &Man, h: &mut Khung, trang: &[u32]) {
        for &t in trang {
            man.borrow_mut().sang_trang(t);
            h.run_steps(3);
            phim(h, egui::Key::B);
        }
    }

    fn vao_loc_trang(man: &Man, h: &mut Khung) {
        man.borrow_mut().dat_loc(BoLoc::Trang);
        cho_den(man, h, "lưới Trắng đã vẽ", |m| !m.loc_nghi.o_man.is_empty());
    }

    fn thu_tu(man: &Man) -> Vec<u32> {
        man.borrow().loc_nhan.thu_tu().to_vec()
    }

    fn ctrl_z(h: &mut Khung) {
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(4);
    }

    #[test]
    fn gan_b_o_tat_ca_bat_muc_trang_va_luoi_trang_hien_trang_do_chua_scan() {
        let d = thu_muc_mau("loc_trang_chua_scan", &[("a.pdf", 4)]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        man.ty_le = TyLe::CoDinh(0.5);
        let (man, mut h) = khung_nhanh(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, 4);
        cho_den(&man, &mut h, "bảng nhãn đã nạp", |m| m.loc_nhan.id(0).is_some());
        assert!(!man.borrow().loc_nhan.da_quet);
        gan_b(&man, &mut h, &[2]);
        h.get_by_label("Tất cả (1/1)").click();
        h.run_steps(3);
        h.get_by_label("Trắng (1)").click();
        h.run_steps(4);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::Trang);
        assert_eq!(thu_tu(&man), vec![khoa(0, 2)]);
        assert!(man.borrow().loc_nhan.dang_luoi());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_trang_c_tra_trang_ve_noi_dung_roi_khoi_luoi_hoan_tac_tra_lai() {
        let d = thu_muc_da_quet("loc_trang_c", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        gan_b(&man, &mut h, &[0, 1]);
        vao_loc_trang(&man, &mut h);
        assert_eq!(thu_tu(&man), vec![khoa(0, 0), khoa(0, 1)]);
        phim(&mut h, egui::Key::C);
        assert_eq!(thu_tu(&man), vec![khoa(0, 1)], "C: trang rời lưới Trắng");
        assert_eq!(duyet_cua(&d, "a.pdf", 0).unwrap().nhan, Some(NhanDuyet::NoiDung));
        ctrl_z(&mut h);
        assert_eq!(thu_tu(&man), vec![khoa(0, 0), khoa(0, 1)], "Ctrl+Z trả trang về Trắng");
        assert_eq!(duyet_cua(&d, "a.pdf", 0).unwrap().nhan, Some(NhanDuyet::Trang));
        // Hết trang Trắng: ở lại lưới, không tự nhảy
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(3);
        phim(&mut h, egui::Key::C);
        assert!(thu_tu(&man).is_empty());
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::Trang);
        h.get_by_label_contains("Không còn trang Trắng");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_trang_enter_va_space_mo_phong_to() {
        let d = thu_muc_da_quet("loc_trang_phong_to", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        gan_b(&man, &mut h, &[0, 1]);
        vao_loc_trang(&man, &mut h);
        phim(&mut h, egui::Key::Space);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 0)));
        phim(&mut h, egui::Key::Escape);
        assert!(man.borrow().phong_to.is_none());
        phim(&mut h, egui::Key::Enter);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 0)), "Enter ở lưới Trắng mở phóng to");
        phim(&mut h, egui::Key::Escape);
        let (k1, o1) = man.borrow().loc_nghi.o_man[1];
        bam_dup(&mut h, o1.center() - egui::vec2(0.0, 20.0));
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(k1), "bấm đúp ô lưới Trắng");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phong_to_tat_ca_b_enter_gan_trang_sang_trang_ke_ctrl_z_man_chinh_tra_lai() {
        let d = thu_muc_da_quet("loc_trang_hop_tat_ca", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        phim(&mut h, egui::Key::Space);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 0)));
        h.get_by_label_contains("gán nhãn:");
        phim(&mut h, egui::Key::B);
        assert!(!man.borrow().loc_nhan.trang_bo(0, 0), "B trong hộp chỉ chọn nhãn");
        phim(&mut h, egui::Key::Enter);
        assert!(man.borrow().loc_nhan.trang_bo(0, 0));
        assert_eq!(duyet_cua(&d, "a.pdf", 0).unwrap().nhan, Some(NhanDuyet::Trang));
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 1)), "sang trang kế");
        ctrl_z(&mut h);
        assert!(!man.borrow().loc_nhan.trang_bo(0, 0), "Ctrl+Z hoàn tác bước của màn chính");
        assert!(man.borrow().phong_to.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phong_to_luoi_trang_c_enter_bo_trang_khoi_danh_sach_dung_vi_tri_cu() {
        let d = thu_muc_da_quet("loc_trang_hop_c", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        gan_b(&man, &mut h, &[0, 1, 2]);
        vao_loc_trang(&man, &mut h);
        man.borrow_mut().chon_o_nghi(khoa(0, 1));
        h.run_steps(2);
        phim(&mut h, egui::Key::Space);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 1)));
        phim(&mut h, egui::Key::C);
        assert!(man.borrow().loc_nhan.trang_bo(0, 1), "C trong hộp chỉ chọn nhãn");
        phim(&mut h, egui::Key::Enter);
        assert!(!man.borrow().loc_nhan.trang_bo(0, 1));
        assert_eq!(thu_tu(&man), vec![khoa(0, 0), khoa(0, 2)]);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.k), Some(khoa(0, 2)), "đứng vị trí cũ");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn doi_bo_loc_khong_doc_lai_nen() {
        let d = thu_muc_da_quet("loc_trang_khong_doc", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        cho_den(&man, &mut h, "đọc nền xong", |m| m.loc_nhan.nhan.is_none() && !m.loc_nhan.can_doc);
        gan_b(&man, &mut h, &[0]);
        for l in [BoLoc::Trang, BoLoc::NghiTrang, BoLoc::NghiXoay, BoLoc::TatCa] {
            man.borrow_mut().dat_loc(l);
            h.run_steps(3);
            assert!(!man.borrow().loc_nhan.can_doc && man.borrow().loc_nhan.nhan.is_none(), "{l:?}: không đọc lại nền");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ctrl_z_o_luoi_chi_hoan_tac_nhom_bo_loc_do() {
        let d = thu_muc_da_quet("loc_trang_ctrl_z", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        gan_b(&man, &mut h, &[0]);
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        cho_den(&man, &mut h, "lưới Nghi", |m| !m.loc_nghi.o_man.is_empty());
        assert_eq!(thu_tu(&man), vec![khoa(0, 3)]);
        phim(&mut h, egui::Key::Enter);
        assert!(man.borrow().loc_nhan.trang_bo(0, 3));
        // Ở Trắng chưa có bước nào của nhóm: Ctrl+Z không đụng gì
        man.borrow_mut().dat_loc(BoLoc::Trang);
        h.run_steps(3);
        ctrl_z(&mut h);
        assert!(man.borrow().loc_nhan.trang_bo(0, 0) && man.borrow().loc_nhan.trang_bo(0, 3));
        // Ở Nghi trắng: hoàn tác đúng bước Enter, B của màn chính còn nguyên
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        h.run_steps(3);
        ctrl_z(&mut h);
        assert!(!man.borrow().loc_nhan.trang_bo(0, 3));
        assert!(man.borrow().loc_nhan.trang_bo(0, 0));
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ===================================================================================================================
// Sửa theo review: hoàn tác duyệt, file đã ghi đè, góc theo mức, khung cắt theo trang gốc, kiểm Nghi ở nền, xem trước
// ===================================================================================================================

mod sua_theo_review {
    use super::viec_luoi::ViecLuoi;
    use super::loc_trang::BoLoc;
    use super::nghi::{dem, man_nghi, thu_muc_da_quet};
    use super::sua_vung::{BoVung, Muc};
    use super::thuc_hien::{chay_xong, man_chay_duoc};
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, CauHinhGhi, DuyetTrang, NhanDuyet, ThuMuc, VungFile};
    use hop_thuc_hien::{CheDoLuu, Hop};

    const TAT_CA: Muc = Muc::Chung(ApTrang::TatCa);

    fn bo_co_file() -> BoVung {
        let mut b = BoVung::moi(ThuMuc::default());
        b.doi_file(Some((1, 1)), VungFile::default());
        b
    }

    fn xoay_tt(ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang, gia_tri }
    }

    /// Hoàn tác bước do duyệt tạo trả lại thao tác riêng và báo đúng các trang đổi duyệt; bước vẽ vùng trước đó không
    /// làm mất xoay đã duyệt.
    #[test]
    fn hoan_tac_buoc_duyet_tra_lai_xoay_rieng_va_trang_doi_duyet_theo_thu_tu() {
        let mut b = bo_co_file();
        assert!(b.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &Muc::Rieng(vec![0])));
        let xac_nhan = DuyetTrang { nhan: None, xac_nhan_xoay: true };
        let doi = vec![(5, DuyetTrang::default(), xac_nhan)];
        b.ghi_buoc_duyet(doi.clone());
        b.thay_thao_tac_rieng(vec![xoay_tt(ApTrang::MotTrang(5), 90)]);
        assert!(b.hoan_tac());
        assert!(b.vf.thao_tac.is_empty(), "bước duyệt trả lại xoay riêng như trước");
        assert_eq!(b.lay_duyet_khoi_phuc(), Some(doi));
        assert!(b.lay_duyet_khoi_phuc().is_none(), "lấy 1 lần");
        assert_eq!(b.vf.vung.len(), 1, "vùng vẽ trước đó còn nguyên");
        assert!(b.hoan_tac() && b.vf.vung.is_empty());
        assert!(b.lay_duyet_khoi_phuc().is_none(), "bước vẽ vùng không mang duyệt");
        // Đổi file: bước cũ không còn trả lại phần riêng / duyệt (duyệt, lượt chạy xen giữa làm bản chụp lệch)
        b.ghi_buoc_duyet(vec![(1, DuyetTrang::default(), xac_nhan)]);
        b.doi_file(Some((1, 1)), VungFile { luc: 1, thao_tac: vec![xoay_tt(ApTrang::MotTrang(1), 180)], ..Default::default() });
        assert!(b.hoan_tac());
        assert_eq!(b.vf.thao_tac.len(), 1, "phần riêng của file không bị bước cũ ghi đè");
        assert!(b.lay_duyet_khoi_phuc().is_none());
    }

    /// Ctrl+Z ở màn chính sau khi xác nhận Nghi xoay: trang quay về hàng Nghi xoay, xoay và duyệt cùng được hoàn tác.
    #[test]
    fn ctrl_z_man_chinh_hoan_tac_xac_nhan_nghi_xoay_va_nhan_trang_nhat_quan() {
        let d = thu_muc_da_quet("sua_duyet", &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        let id = man.borrow().bo.id_file.unwrap();
        assert!(man.borrow_mut().bo.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &Muc::Rieng(vec![0])));
        let duyet_trang_2 = || kho_xg::doc_duyet(&mut kho_xg::kho(), id).and_then(|f| f.trang.get(&2).copied()).unwrap_or_default();
        // Nghi xoay: xoay thử rồi xác nhận trang 3 (chỉ số 2)
        man.borrow_mut().dat_loc(BoLoc::NghiXoay);
        h.run_steps(3);
        man.borrow_mut().lam_viec_luoi(ViecLuoi::XoayThu);
        man.borrow_mut().lam_viec_luoi(ViecLuoi::XacNhanXoay);
        assert_eq!(dem(&man).1, 0);
        assert!(duyet_trang_2().xac_nhan_xoay);
        assert!(man.borrow().bo.vf.thao_tac.iter().any(|t| t.ap_trang == ApTrang::MotTrang(2) && t.gia_tri == 270));
        // Ctrl+Z (màn chính) lần 1: bỏ xác nhận (xoay thử còn); trang về hàng Nghi xoay
        man.borrow_mut().hoan_tac_chinh();
        assert!(!duyet_trang_2().xac_nhan_xoay, "duyệt trong kho cũng được trả lại");
        assert_eq!(dem(&man).1, 1, "trang quay lại hàng Nghi xoay");
        assert!(man.borrow().bo.vf.thao_tac.iter().any(|t| t.ap_trang == ApTrang::MotTrang(2) && t.gia_tri == 270));
        // Lần 2: bỏ xoay thử; lần 3: bỏ vùng vẽ — xoay không còn mà duyệt không lệch
        man.borrow_mut().hoan_tac_chinh();
        assert!(man.borrow().bo.vf.thao_tac.is_empty(), "{:?}", man.borrow().bo.vf.thao_tac);
        assert_eq!(man.borrow().bo.vf.vung.len(), 1);
        man.borrow_mut().hoan_tac_chinh();
        assert!(man.borrow().bo.vf.vung.is_empty() && man.borrow().bo.vf.thao_tac.is_empty());
        assert_eq!(dem(&man).1, 1);
        // Gán nhãn Trắng ở Nghi trắng cũng hoàn tác được bằng Ctrl+Z màn chính
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        h.run_steps(3);
        let con_truoc = dem(&man).0;
        man.borrow_mut().lam_viec_luoi(ViecLuoi::Xong);
        assert_eq!(dem(&man).0, con_truoc - 1);
        man.borrow_mut().hoan_tac_chinh();
        assert_eq!(dem(&man).0, con_truoc, "nhãn Trắng được hoàn tác, trang về hàng Nghi trắng");
        assert!(!kho_xg::doc_duyet(&mut kho_xg::kho(), id).is_some_and(|f| f.trang.values().any(|t| t.nhan == Some(NhanDuyet::Trang))));
        // Hoàn tác bằng lịch sử của bộ lọc không để lại bước thừa ở màn chính
        man.borrow_mut().dat_loc(BoLoc::NghiXoay);
        h.run_steps(3);
        man.borrow_mut().lam_viec_luoi(ViecLuoi::XoayThu);
        man.borrow_mut().lam_viec_luoi(ViecLuoi::HoanTac);
        assert!(!man.borrow().bo.co_hoan_tac(), "bước duyệt đã hoàn tác bằng lịch sử duyệt thì bỏ khỏi lịch sử chính");
        let _ = DuyetTrang::default();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// File đã ghi đè: mở như hiện có (không áp lại thao tác cũ), sửa tiếp khoá theo nội dung mới, không đếm cần chạy.
    #[test]
    fn mo_file_da_ghi_de_khong_ap_lai_thao_tac_cu_va_du_lieu_moi_khoa_theo_id_hien_tai() {
        let d = thu_muc_mau("sua_ghi_de", &[("a.pdf", 2)]);
        let mut man = man_chay_duoc(&d);
        let id_goc = man.bo.id_file.unwrap();
        man.bo.tm.thao_tac = vec![xoay_tt(ApTrang::TatCa, 90)];
        man.bo.doi_chung();
        assert!(man.bo.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &Muc::Rieng(vec![0])));
        bam_chay_cho(&mut man, false);
        let Some(Hop::ThucHien(mut hop)) = man.hoi_chay.take() else { panic!("không có hộp Thực hiện") };
        hop.dat_che_do(CheDoLuu::GhiDe);
        man.xac_nhan_thuc_hien(hop);
        chay_xong(&mut man);
        assert!(man.bo.da_ghi_de, "file đang xem đã là kết quả ghi đè");
        assert_ne!(man.bo.id_file, Some(id_goc));
        assert!(man.bo.vf.vung.is_empty() && man.bo.vf.thao_tac.is_empty(), "vùng riêng của nguồn gốc không áp lại");
        assert_eq!(man.bo.bien_doi(0), Default::default(), "không xoay thêm lần nữa trên Gốc / Đích");
        assert!(man.chu_trang_thai().contains("Đã ghi đè") || man.kho_trang.is_empty());
        // Sửa tiếp: khoá theo id hiện tại; bản của nguồn gốc không bị ghi
        assert!(man.bo.them_ve((0.3, 0.3, 0.2, 0.2), LoaiVung::Xoa, &Muc::Rieng(vec![1])));
        man.ghi_ngay();
        let (id_moi, mut k) = (man.bo.id_file.unwrap(), kho_xg::kho());
        assert_eq!(kho_xg::doc_vung_file(&mut k, id_moi).unwrap().vung.len(), 1);
        let cu = kho_xg::doc_vung_file(&mut k, id_goc).unwrap();
        assert_eq!(cu.vung.len(), 1);
        assert_eq!(cu.vung[0].ap_trang, ApTrang::MotTrang(0), "bản của nguồn gốc nguyên vẹn");
        drop(k);
        // Xoay / cắt không đặt thêm được (đã áp vào file)
        assert!(!man.bo.dat_thao_tac(LoaiThaoTac::Xoay, &TAT_CA, 90, true));
        assert!(!man.bo.them_ve((0.1, 0.1, 0.5, 0.5), LoaiVung::Giu, &TAT_CA));
        // Cấu hình còn xoay: sẽ bị bỏ qua → không đếm là cần chạy; đổi về chỉ xoá ghim thì chạy lại được
        assert!(!man.da_sua(0) && man.can_chay().is_empty());
        man.bo.tm.thao_tac.clear();
        man.bo.doi_chung();
        assert!(man.da_sua(0), "chỉ còn vùng xoá: chạy lại được");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Bấm Thực hiện không đọc Nghi ở luồng giao diện: lúc bấm chỉ báo đang kiểm tra, hộp mở khi luồng nền xong.
    #[test]
    fn bam_thuc_hien_kiem_nghi_o_nen_khong_chan_luong_giao_dien() {
        let d = thu_muc_mau("sua_kiem_nghi", &[("a.pdf", 1), ("b.pdf", 1)]);
        let mut man = man_chay_duoc(&d);
        man.chon_chay = vec![true; man.ds.len()];
        man.bam_chay_voi(true, &Default::default());
        assert!(man.cho_nghi.is_some() && man.hoi_chay.is_none(), "chưa mở hộp ngay: đang kiểm ở nền");
        man.bam_chay_voi(true, &Default::default());
        assert!(man.hoi_chay.is_none(), "bấm lần nữa khi đang kiểm không làm gì");
        let ctx = egui::Context::default();
        let het = std::time::Instant::now() + Duration::from_secs(10);
        while man.hoi_chay.is_none() && std::time::Instant::now() < het {
            std::thread::sleep(Duration::from_millis(10));
            man.nhan_kiem_nghi(&ctx);
        }
        assert!(matches!(man.hoi_chay, Some(Hop::ThucHien(_))) && man.cho_nghi.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// R / [ ] / ↺0 ở mức chung tính từ giá trị của đúng mức, không từ góc đang thắng ở trang đang xem.
    #[test]
    fn xoay_nghieng_muc_chung_tinh_tu_gia_tri_cua_muc() {
        let mut b = bo_co_file();
        // Trang 3 (từ 0) có xoay riêng 90°; xem trang 3, bấm xoay 90° ở Mọi trang → Mọi trang = 90° (không phải 180°)
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![3]), 90, true));
        assert!(b.xoay(&TAT_CA, 3, 90));
        assert_eq!(b.tm.thao_tac, vec![xoay_tt(ApTrang::TatCa, 90)]);
        assert_eq!(b.bien_doi(3).xoay, 90, "Trang chọn vẫn thắng");
        // Mức Lẻ chưa có mục: bắt đầu từ giá trị thừa hưởng của Mọi trang (90°) dù trang xem đang ở 270°
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![0]), 270, true));
        assert!(b.xoay(&Muc::Chung(ApTrang::Le), 0, 90));
        assert!(b.tm.thao_tac.contains(&xoay_tt(ApTrang::Le, 180)), "{:?}", b.tm.thao_tac);
        // Nghiêng: [ ] cộng vào giá trị của mức
        assert!(b.dat_nghieng(&TAT_CA, 20, true));
        assert!(b.dat_nghieng(&Muc::Rieng(vec![0]), -90, true));
        assert!(b.nghieng_them(&TAT_CA, 0, 5, true));
        assert_eq!(b.gia_tri_hien(LoaiThaoTac::Nghieng, &TAT_CA, 0), 25, "không lấy -9,0° của trang 0");
    }

    /// Đặt về giá trị mức thấp hơn thì bỏ mục; đặt 0 khi mức thấp hơn khác 0 vẫn là mục "giữ nguyên".
    #[test]
    fn dat_ve_gia_tri_mac_dinh_bo_muc_o_moi_muc() {
        let mut b = bo_co_file();
        assert!(b.dat_nghieng(&Muc::Chung(ApTrang::Le), 15, true) && b.dat_nghieng(&Muc::Chung(ApTrang::Le), 0, true));
        assert!(b.tm.thao_tac.is_empty(), "Lẻ về 0 = như Mọi trang (0) → bỏ mục");
        assert!(b.dat_nghieng(&Muc::Rieng(vec![2]), 40, true) && b.nghieng_ve_0(&Muc::Rieng(vec![2])));
        assert!(b.vf.thao_tac.is_empty(), "Trang chọn về 0 = như phần chung → bỏ mục");
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &TAT_CA, 90, true));
        assert!(!b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::Chan), 90, true), "Chẵn = Mọi trang → không cần mục, không đổi");
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::Chan), 180, true) && b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Chung(ApTrang::Chan), 90, true));
        assert_eq!(b.tm.thao_tac, vec![xoay_tt(ApTrang::TatCa, 90)], "Chẵn về giá trị của Mọi trang → bỏ mục");
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![1]), 0, true));
        assert_eq!(b.vf.thao_tac, vec![xoay_tt(ApTrang::MotTrang(1), 0)], "0 khi chung xoay 90° là 'giữ nguyên' — giữ mục");
    }

    /// Nhân bản vùng chung ra vùng chung (vùng riêng luôn là Trang chọn).
    #[test]
    fn nhan_ban_vung_chung_ra_vung_chung() {
        let mut b = bo_co_file();
        assert!(b.them_ve((0.2, 0.2, 0.3, 0.3), LoaiVung::Xoa, &TAT_CA));
        assert!(b.nhan_ban((false, 0), (1000, 1000), 100.0));
        assert_eq!((b.tm.vung.len(), b.vf.vung.len()), (2, 0));
        assert_eq!(b.tm.vung[1].ap_trang, ApTrang::TatCa);
        assert_eq!(b.chon, vec![(false, 1)]);
        assert!(b.them_ve((0.2, 0.2, 0.3, 0.3), LoaiVung::Xoa, &Muc::Rieng(vec![2])));
        assert!(b.nhan_ban((true, 0), (1000, 1000), 100.0));
        assert_eq!((b.vf.vung.len(), b.vf.vung[1].ap_trang), (2, ApTrang::MotTrang(2)));
    }

    /// Dải cắt và khung giữ lưu theo trang gốc: đổi xoay sau đó vẫn cắt đúng phần nội dung đã chọn.
    #[test]
    fn dai_cat_va_khung_giu_theo_trang_goc_khi_doi_xoay() {
        let mut b = bo_co_file();
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &TAT_CA, 90, true));
        // Bật cắt mép trái đang thấy (trang xoay 90°): lưu vào cạnh dưới của trang gốc
        assert!(b.bat_tat(ViTri::CanhTrai, true, &TAT_CA, 0));
        assert_eq!(b.tm.vung[0].vi_tri, ViTri::CanhDuoi);
        assert!(b.co_vung(ViTri::CanhTrai, true, 0) && !b.co_vung(ViTri::CanhPhai, true, 0));
        let k = b.bien_doi(0).khung.unwrap();
        assert!(k.x > 0.0 && k.y == 0.0 && k.cao == 1.0 && k.rong < 1.0, "mép trái đang thấy: {k:?}");
        // Đổi về không xoay: vẫn là dải ở mép dưới của nội dung
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &TAT_CA, 0, true));
        let k = b.bien_doi(0).khung.unwrap();
        assert!(k.x == 0.0 && k.y == 0.0 && k.rong == 1.0 && k.cao < 1.0, "mép dưới của nội dung: {k:?}");
        // Tắt bằng chính nút mép đang thấy
        assert!(b.dat_thao_tac(LoaiThaoTac::Xoay, &TAT_CA, 90, true));
        assert!(!b.bat_tat(ViTri::CanhTrai, true, &TAT_CA, 0) && b.tm.vung.is_empty());
    }

    #[test]
    fn ve_khung_giu_tren_trang_xoay_luu_theo_trang_goc_va_hien_dung_cho() {
        let d = thu_muc_mau("sua_khung_goc", &[("a.pdf", 1)]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        man.bo.tm.thao_tac = vec![xoay_tt(ApTrang::TatCa, 90)];
        man.bd_hien = vec![man.bo.bien_doi(0)];
        man.ve = Some(LoaiVung::Giu);
        man.loc_trang = LocTrang::TatCa;
        man.them_ve((0.1, 0.2, 0.3, 0.4), 0);
        let k = man.bo.bien_doi(0).khung.unwrap();
        let tl = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(tl(k.x, 0.1) && tl(k.y, 0.2) && tl(k.rong, 0.3) && tl(k.cao, 0.4), "khung hiện đúng chỗ đã vẽ: {k:?}");
        let g = giu_ti_le(&man, &man.bo.tm.vung[0], 0);
        assert!(!tl(g.x, 0.1) || !tl(g.rong, 0.3), "lưu theo trang gốc (chưa xoay): {g:?}");
        // Bỏ xoay: khung theo nội dung nên dịch chỗ trên trang không xoay
        man.bo.tm.thao_tac.clear();
        let k0 = man.bo.bien_doi(0).khung.unwrap();
        assert_eq!(k0, g);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Ảnh Đích đánh mã theo từng trang: vùng / thao tác của trang khác không làm trang này vẽ lại.
    #[test]
    fn ma_anh_dich_theo_tung_trang() {
        let d = thu_muc_mau("sua_ma_trang", &[("a.pdf", 5)]);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        let ma = |m: &ManXoaGhim, t: u32| super::khung_trang::ma_trang(&m.cau_hinh_xem().0, t, &m.bo.bien_doi(t));
        let truoc: Vec<u64> = (0..5).map(|t| ma(&man, t)).collect();
        assert!(man.bo.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &Muc::Rieng(vec![3])));
        assert!(man.bo.dat_thao_tac(LoaiThaoTac::Xoay, &Muc::Rieng(vec![1]), 90, true));
        let sau: Vec<u64> = (0..5).map(|t| ma(&man, t)).collect();
        assert_eq!([truoc[0], truoc[2], truoc[4]], [sau[0], sau[2], sau[4]], "trang không liên quan giữ ảnh cũ");
        assert!(truoc[3] != sau[3] && truoc[1] != sau[1]);
        assert!(man.bo.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &TAT_CA));
        assert!((0..5).all(|t| ma(&man, t) != sau[t as usize]), "vùng chung đổi mọi trang");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Tự chỉnh nghiêng: có ô trong Cấu hình; xem trước dùng đúng góc đo như lúc xuất, đo ở nền một lần.
    #[test]
    fn tu_chinh_nghieng_bat_o_cau_hinh_va_xem_truoc_dung_goc_do() {
        use crate::chuc_nang::xoa_ghim::core::nghieng::{self, mau};
        let d = std::env::temp_dir().join(format!("dema4_man_xg_tu_nghieng_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        mau::ghi_pdf(&d.join("a.pdf"), &[(mau::noi_dung_chu(3.0), 0)]);
        let doc = mupdf::pdf::PdfDocument::open(d.join("a.pdf").to_str().unwrap()).unwrap();
        let mong = nghieng::do_nghieng_trang(&doc.load_page(0).unwrap()).unwrap();
        assert!(mong.abs() >= nghieng::NGHIENG_TOI_THIEU, "trang mẫu phải đo ra nghiêng: {mong}");
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        // Bật từ hộp Cấu hình
        let mut c = man.cau_hinh_thu_muc().unwrap();
        assert!(!c.tc.tu_nghieng);
        c.tc.tu_nghieng = true;
        man.ap_cau_hinh_thu_muc(c);
        assert!(man.bo.tm.tuy_chon.tu_nghieng);
        let (man, mut h) = khung_thu(man, 1500.0, 900.0);
        cho_so_trang(&man, &mut h, 1);
        for _ in 0..400 {
            h.run_steps(1);
            if man.borrow().bd_hien.first().is_some_and(|b| b.nghieng != 0) {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(man.borrow().bd_hien[0].nghieng, mong, "xem trước dùng đúng góc đo như lúc xuất");
        // Nghiêng tay thắng góc đo
        assert!(man.borrow_mut().bo.dat_nghieng(&TAT_CA, 70, true));
        h.run_steps(3);
        assert_eq!(man.borrow().bd_hien[0].nghieng, 70);
        // Tắt: bỏ góc đo
        man.borrow_mut().bo.tm.tuy_chon.tu_nghieng = false;
        man.borrow_mut().bo.nghieng_ve_0(&TAT_CA);
        h.run_steps(3);
        assert_eq!(man.borrow().bd_hien[0].nghieng, 0);
        let _ = (CauHinhGhi::default(), std::fs::remove_dir_all(&d));
    }
}

// ===================================================================================================================
// Đưa màn vào từng trạng thái của prototype để chụp đối chiếu (dùng ở `app::tests::chup`)
// ===================================================================================================================

pub(crate) mod chup {
    use super::loc_trang::BoLoc;
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
    use crate::giao_dien::bo_chon::PhimPhu;

    /// Thư mục 3 file 4 trang đã có kết quả Scan hướng (trang Nghi trắng + Nghi xoay) — cho các trạng thái lưới Nghi.
    pub(crate) fn thu_muc_nghi() -> PathBuf {
        super::nghi::thu_muc_da_quet("chup_nghi", &["HS_001.pdf", "HS_002.pdf", "HS_003.pdf"])
    }

    /// Đã đọc xong số trang mọi file, ảnh trang đầu đã về (và dữ liệu Nghi đã đọc nếu `nghi`).
    pub(crate) fn san_sang(man: &ManXoaGhim, nghi: bool) -> bool {
        !man.kho_trang.is_empty() && man.thong_tin.iter().all(Option::is_some) && man.anh.contains_key(&0) && (!nghi || man.loc_nhan.da_quet)
    }

    /// Đang đợi kiểm trang Nghi sau khi bấm Thực hiện.
    pub(crate) fn dang_cho_nghi(man: &ManXoaGhim) -> bool {
        man.cho_nghi.is_some()
    }

    /// Ô trang Gốc `t` trên màn ở khung hình vừa vẽ.
    pub(crate) fn o_trang_goc(man: &ManXoaGhim, t: u32) -> Option<egui::Rect> {
        man.o_goc_man.iter().find(|(x, _)| *x == t).map(|x| x.1)
    }

    /// Trang `t` của file đang xem: phạm vi Trang chọn, chỉ trang đó.
    fn chi_trang(man: &mut ManXoaGhim, t: u32) {
        man.chon_loc_trang(LocTrang::TrangChon);
        man.bam_trang(t, PhimPhu::default(), true);
    }

    /// Trạng thái Crop như prototype `#mo-cat`: trang 3 xoay 180° + nghiêng −10°, công cụ Crop, phạm vi Mọi trang.
    fn crop_trang_3(man: &mut ManXoaGhim) {
        let t = 2.min(man.so_trang_xem().saturating_sub(1));
        chi_trang(man, t);
        man.xoay_chon(180);
        man.bo.dat_nghieng(&Muc::Rieng(vec![t]), -100, true);
        man.chon_loc_trang(LocTrang::TatCa);
        man.chon_cong_cu(CongCu::Crop);
    }

    /// Đưa màn (đã `san_sang`) vào trạng thái tương ứng `#hash` của prototype. Hash không cần dựng gì thêm thì để nguyên.
    pub(crate) fn dat(man: &mut ManXoaGhim, ctx: &egui::Context, hash: &str) {
        match hash {
            "mo" => {
                // Góc TT + Mép trái bật, đang chọn vùng Góc trên trái (thanh nổi của vùng hiện)
                for v in [ViTri::GocTrenTrai, ViTri::CanhTrai] {
                    if !man.bo.co_vung(v, false, man.trang) {
                        man.bat_tat_co_san(v);
                    }
                }
                man.bo.chon = man.bo.tm.vung.iter().position(|z| z.vi_tri == ViTri::GocTrenTrai).map(|i| (false, i)).into_iter().collect();
            }
            "mo-chon" => {
                // Phạm vi Trang chọn, chọn trang 2, 4, 5 (đang xem trang 2)
                man.chon_loc_trang(LocTrang::TrangChon);
                man.bam_trang(3, PhimPhu::default(), true);
                for t in [4, 1] {
                    man.bam_trang(t, PhimPhu { ctrl: true, shift: false }, true);
                }
            }
            "mo-cat" => crop_trang_3(man),
            "mo-cat-giu" => {
                crop_trang_3(man);
                let t = man.trang;
                man.bo.them_ve((0.1, 0.07, 0.8, 0.82), LoaiVung::Giu, &Muc::Rieng(vec![t]));
                man.chon_loc_trang(LocTrang::TrangChon);
            }
            "mo-nghieng" => {
                chi_trang(man, 0);
                man.bo.dat_nghieng(&Muc::Rieng(vec![0]), -300, true);
                man.chon_loc_trang(LocTrang::TatCa);
            }
            "mo-quet" => man.bam_scan_huong(ctx),
            "mo-nghi-trang" => man.dat_loc(BoLoc::NghiTrang),
            "mo-nghi-xoay" => man.dat_loc(BoLoc::NghiXoay),
            "mo-trang" => {
                // 3 trang Trắng ở file đầu + 1 trang ở file thứ hai (nếu có), rồi bật bộ lọc Trắng
                man.chon_chay.iter_mut().for_each(|t| *t = true);
                for (vao, trang) in [(0u32, 0u32), (0, 1), (0, 3), (1, 2)] {
                    if (vao as usize) >= man.ds.len() || !man.bao_dam_file_nhan(vao as usize) {
                        continue;
                    }
                    let k = crate::chuc_nang::xoa_ghim::core::bang_nhan::KhoaTrang { vao, trang };
                    let doi = man.loc_nhan.bang.gan(crate::chuc_nang::xoa_ghim::core::bang_nhan::LocXg::TatCa, &[k], &[k], NhanDuyet::Trang);
                    man.ghi_sua(&doi, true);
                }
                man.dat_loc(BoLoc::Trang);
            }
            "mo-hoi-scan" => {
                // Một trang đã có nhãn tay ở file đã Scan → bấm Scan hướng hỏi trước khi bỏ nhãn
                man.dat_loc(BoLoc::TatCa);
                let k = crate::chuc_nang::xoa_ghim::core::bang_nhan::KhoaTrang { vao: 0, trang: 0 };
                if man.bao_dam_file_nhan(0) {
                    let doi = man.loc_nhan.bang.gan(crate::chuc_nang::xoa_ghim::core::bang_nhan::LocXg::TatCa, &[k], &[k], NhanDuyet::Trang);
                    man.ghi_sua(&doi, true);
                }
                man.bam_scan_huong(ctx);
            }
            "mo-nghi-xoay-to" => {
                man.dat_loc(BoLoc::NghiXoay);
                if let Some(&k) = man.loc_nhan.thu_tu().first() {
                    man.mo_phong_to(k);
                }
            }
            "mo-to" => man.mo_phong_to_trang(2.min(man.so_trang_xem().saturating_sub(1))),
            "mo-thuc-hien" | "mo-chua-duyet" => man.bam_chay(false),
            _ => {}
        }
    }
}

/// Hành vi cần giữ nguyên khi thay lưới Nghi, và hiện tượng ảnh lưới bị xin lại lúc rảnh.
mod khoa_luoi {
    use super::nghi::{cho_den, id_cua, phim, Khung, Man};
    use super::*;
    use crate::chuc_nang::xoa_ghim::gui::loc_trang::BoLoc;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg};
    use std::time::Instant;

    /// Như `khung_nhanh` nhưng đặt được `pixels_per_point` (màn Retina = 2).
    fn khung_ppp(man: ManXoaGhim, rong: f32, cao: f32, ppp: f32) -> (Man, Khung) {
        let man = std::rc::Rc::new(std::cell::RefCell::new(man));
        let m2 = man.clone();
        let mut da_cai = false;
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_pixels_per_point(ppp).with_step_dt(0.05).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            m2.borrow_mut().ve(ui, &mut CauHinhXoaGhim::default());
        });
        (man, h)
    }

    /// Lưới Nghi trắng của `so_file` file (mỗi file 2 trang nghi trắng), cỡ ảnh `co_anh`, màn `rong × cao` ở `ppp`.
    fn man_luoi(ten: &str, so_file: usize, co_anh: f32, rong: f32, cao: f32, ppp: f32) -> (Man, Khung, PathBuf) {
        let ten_file: Vec<String> = (0..so_file).map(|i| format!("f{i:02}.pdf")).collect();
        let ds: Vec<&str> = ten_file.iter().map(String::as_str).collect();
        let d = nghi::thu_muc_da_quet(ten, &ds);
        let mut man = man_khong_but();
        man.mo_thu_muc(d.clone());
        man.ty_le = TyLe::CoDinh(0.5);
        let (man, mut h) = khung_ppp(man, rong, cao, ppp);
        cho_so_trang(&man, &mut h, 4);
        cho_den(&man, &mut h, "dữ liệu Nghi đã đọc", |m| m.loc_nhan.da_quet);
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        man.borrow_mut().loc_nghi.co_anh = co_anh;
        h.run_steps(3);
        (man, h, d)
    }

    fn so_cot_cua(m: &ManXoaGhim) -> usize {
        let o = &m.loc_nghi.o_man;
        o.first().map_or(0, |(_, r0)| o.iter().filter(|(_, r)| (r.top() - r0.top()).abs() < 1.0).count())
    }

    fn so_cot(man: &Man) -> usize {
        so_cot_cua(&man.borrow())
    }

    fn so_yeu_cau(man: &Man) -> usize {
        man.borrow().loc_nghi.so_yeu_cau_cuoi
    }

    /// Chạy khung hình cách 50 ms tối đa `toi_da`; trả số khung liên tiếp dài nhất không xin ảnh và tổng số yêu cầu mỗi khung.
    fn do_ranh(man: &Man, h: &mut Khung, toi_da: Duration, can: usize) -> (usize, Vec<usize>) {
        let (mut chuoi, mut dai_nhat, mut nhat_ky) = (0, 0, Vec::new());
        let bat_dau = Instant::now();
        while bat_dau.elapsed() < toi_da {
            std::thread::sleep(Duration::from_millis(50));
            h.run_steps(1);
            let y = so_yeu_cau(man);
            nhat_ky.push(y);
            chuoi = if y == 0 { chuoi + 1 } else { 0 };
            dai_nhat = dai_nhat.max(chuoi);
            if chuoi >= can {
                break;
            }
        }
        (dai_nhat, nhat_ky)
    }

    #[test]
    fn luoi_nghi_trang_retina_khong_xin_lai_anh_khi_ranh() {
        let (man, mut h, d) = man_luoi("khoa_luoi_ranh", 20, 140.0, 1600.0, 900.0, 2.0);
        let thay = man.borrow().loc_nghi.o_man.len();
        assert!(thay > 24, "điều kiện trước: lưới phải thấy > 24 ô, thấy {thay}");
        let (dai, nhat_ky) = do_ranh(&man, &mut h, Duration::from_secs(15), 20);
        let _ = std::fs::remove_dir_all(&d);
        assert!(dai >= 20, "bậc {} · {thay} ô: chỉ có {dai} khung liên tiếp không xin ảnh; yêu cầu mỗi khung: {nhat_ky:?}", man.borrow().loc_nghi.bac_cuoi);
    }

    #[test]
    fn luoi_nghi_trang_sau_quyet_dinh_khong_xin_lai_anh_cu() {
        let (man, mut h, d) = man_luoi("khoa_luoi_quyet_dinh", 20, 140.0, 1600.0, 900.0, 2.0);
        assert!(man.borrow().loc_nghi.o_man.len() > 24, "điều kiện trước: > 24 ô thấy");
        let cot = so_cot(&man);
        let (_, truoc) = do_ranh(&man, &mut h, Duration::from_secs(15), 20);
        phim(&mut h, egui::Key::Enter);
        // Đợi dữ liệu nền (nếu có) rồi đo lúc rảnh: chỉ các ô mới lộ ra (≤ số cột) được xin ảnh
        let (dai, nhat_ky) = do_ranh(&man, &mut h, Duration::from_secs(15), 20);
        let _ = std::fs::remove_dir_all(&d);
        assert!(dai >= 20, "sau Enter chỉ có {dai} khung liên tiếp không xin ảnh (trước đó {truoc:?}); sau: {nhat_ky:?}");
        assert!(nhat_ky.iter().all(|&y| y <= cot), "xin lại ảnh ô cũ (số cột {cot}): {nhat_ky:?}");
    }

    #[test]
    fn luoi_nghi_trang_ranh_khong_ve_lai_lien_tuc() {
        let (man, mut h, d) = man_luoi("khoa_luoi_ve_lai", 20, 140.0, 1600.0, 900.0, 2.0);
        let (dai, _) = do_ranh(&man, &mut h, Duration::from_secs(15), 20);
        assert!(dai >= 20, "chưa yên để đo vẽ lại");
        for lan in 0..3 {
            std::thread::sleep(Duration::from_millis(300));
            assert!(h.try_run().is_ok(), "lần {lan}: vẫn đòi vẽ lại ngay khi rảnh");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Chỉ đo: số ô lưới thấy, bậc ảnh và số ô bị xin lại mỗi khung lúc rảnh, ở các màn thường gặp và cỡ ảnh mặc định
    /// (200) / thu nhỏ một nấc (160). In ra, không khẳng định.
    #[test]
    fn luoi_nghi_trang_co_mac_dinh_dem_o_thay_man_nguoi_dung() {
        for co in [200.0, 160.0] {
            for (rong, cao) in [(1440.0, 900.0), (1728.0, 1117.0), (1512.0, 982.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
                let (man, mut h, d) = man_luoi("khoa_luoi_dem_o", 40, co, rong, cao, 2.0);
                let (_, nhat_ky) = do_ranh(&man, &mut h, Duration::from_secs(4), 40);
                let m = man.borrow();
                let cuoi = nhat_ky.iter().rev().take(10).copied().max().unwrap_or(0);
                println!("DO_O {rong}x{cao} ppp2 co{co}: {} ô thấy, {} cột, bậc {}, xin lại tối đa {cuoi} ô/khung ở 10 khung cuối", m.loc_nghi.o_man.len(), so_cot_cua(&m), m.loc_nghi.bac_cuoi);
                drop(m);
                let _ = std::fs::remove_dir_all(&d);
            }
        }
    }

    /// Màn người dùng (2056 × 1138 điểm, ppp 2) và màn 2560 × 1440: ở các cỡ ảnh từ thu nhỏ hết cỡ tới lớn nhất, lúc
    /// rảnh không xin lại ảnh nào, kể cả khi số ô thấy vượt bộ nhớ ảnh lớn.
    #[test]
    fn luoi_man_lon_moi_co_anh_khong_xin_lai_anh_khi_ranh() {
        for (rong, cao) in [(2056.0, 1138.0), (2560.0, 1440.0)] {
            for co in [luoi_trang::CO_ANH_MIN, 160.0, 200.0, 240.0, luoi_trang::CO_ANH_MAX] {
                let (man, mut h, d) = man_luoi("khoa_luoi_man_lon", 100, co, rong, cao, 2.0);
                let (dai, nhat_ky) = do_ranh(&man, &mut h, Duration::from_secs(10), 20);
                let (thay, bac) = (man.borrow().loc_nghi.o_man.len(), man.borrow().loc_nghi.bac_cuoi);
                let _ = std::fs::remove_dir_all(&d);
                assert!(thay > 0, "{rong}x{cao} cỡ {co}: không có ô nào");
                assert!(dai >= 20, "{rong}x{cao} ppp2 cỡ {co}: bậc {bac} · {thay} ô: chỉ {dai} khung liên tiếp không xin ảnh; yêu cầu mỗi khung: {nhat_ky:?}");
                if bac >= 2 {
                    assert!(thay <= 20, "bậc {bac} nhưng thấy {thay} ô (> 20)");
                }
            }
        }
    }

    #[test]
    fn bac_anh_luoi_ha_xuong_khi_nhieu_o() {
        use super::luoi_trang::bac_luoi;
        // Ô lớn, ít ô: giữ bậc cao; quá 20 ô: về bậc 1
        assert_eq!(bac_luoi(360.0, 2.0, 3, 2), 3);
        assert_eq!(bac_luoi(360.0, 2.0, 6, 3), 1);
        // Ô nhỏ: theo quy tắc nền (bậc 1) bất kể số ô
        assert_eq!(bac_luoi(200.0, 2.0, 2, 1), 1);
        assert_eq!(bac_luoi(120.0, 1.0, 20, 9), 0);
    }

    fn gan_menu_phai(h: &mut Khung, p: egui::Pos2) {
        h.hover_at(p);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(3);
    }

    #[test]
    fn menu_chuot_phai_dong_thi_phim_b_c_x_khong_doi_vung() {
        let (man, mut h, d) = man_goc_dich("khoa_luoi_menu_dong", 2);
        h.run_steps(3);
        let truoc = (man.borrow().bo.tm.vung.clone(), man.borrow().bo.vf.vung.clone(), man.borrow().cong_cu);
        for k in [egui::Key::B, egui::Key::C, egui::Key::X] {
            phim(&mut h, k);
        }
        let m = man.borrow();
        assert_eq!((m.bo.tm.vung.clone(), m.bo.vf.vung.clone(), m.cong_cu), truoc, "phím B / C / X khi không có menu không được đổi vùng hay mở Crop");
        assert!(m.ve.is_none(), "không vào chế độ vẽ");
        drop(m);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn menu_chuot_phai_mo_phim_b_doi_vung_bao_ve() {
        let (man, mut h, d) = man_goc_dich("khoa_luoi_menu_mo", 2);
        cho_anh_trang(&man, &mut h, 0);
        let o = o_trang_goc(&man, 0);
        gan_menu_phai(&mut h, o.center());
        assert!(egui::Popup::is_any_open(&h.ctx), "menu chuột phải phải mở");
        phim(&mut h, egui::Key::B);
        assert_eq!(man.borrow().ve, Some(LoaiVung::BaoVe), "B trong menu = vẽ vùng Bảo vệ");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn go_chu_o_loc_ten_khong_kich_hoat_phim_tat() {
        use egui_kittest::kittest::Queryable;
        let (man, mut h, d) = man_goc_dich("khoa_luoi_go_chu", 2);
        h.get_by_label("Lọc tên file").click();
        h.run_steps(3);
        let truoc = (man.borrow().bo.tm.thao_tac.clone(), man.borrow().bo.vf.thao_tac.clone());
        for k in [egui::Key::B, egui::Key::C, egui::Key::R] {
            h.key_press(k);
            h.run_steps(2);
        }
        let m = man.borrow();
        assert_eq!((m.bo.tm.thao_tac.clone(), m.bo.vf.thao_tac.clone()), truoc, "gõ chữ không được xoay");
        let id = id_cua(&d.join("a.pdf"));
        drop(m);
        assert!(kho_xg::doc_duyet(&mut kho_xg::kho(), id).is_none_or(|f| f.trang.is_empty()), "không ghi nhãn duyệt");
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ===================================================================================================================
// Nhãn Trắng / Nội dung: bảng nhãn trong bộ nhớ, phím B / C ở Gốc | Đích, hoàn tác theo trang, đọc nền
// ===================================================================================================================

mod nhan_trang {
    use super::loc_trang::BoLoc;
    use super::nghi::{cho_den, duyet_cua, id_cua, khung_nhanh, man_nghi, phim, thu_muc_da_quet, Khung, Man};
    use super::thuc_hien::{chay_xong, man_chay_duoc, ok_hop};
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::bang_nhan::{KhoaTrang, LocXg};
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, NhanDuyet};
    use crate::chuc_nang::xoa_ghim::core::lo;
    use egui_kittest::kittest::Queryable;
    use hop_thuc_hien::{CheDoLuu, Hop};

    /// Mở thư mục `d` (đã có `so_trang` trang mỗi file) và chờ biết số trang + bảng nhãn đã nạp.
    fn man_da_nap(d: &Path, so_trang: usize) -> (Man, Khung) {
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.to_path_buf());
        man.ty_le = TyLe::CoDinh(0.5);
        let (man, mut h) = khung_nhanh(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, so_trang);
        cho_den(&man, &mut h, "bảng nhãn đã nạp", |m| m.loc_nhan.id(0).is_some());
        (man, h)
    }

    fn duyet_nhan(d: &Path, ten: &str, trang: u32) -> Option<NhanDuyet> {
        duyet_cua(d, ten, trang).and_then(|t| t.nhan)
    }

    fn trang_bo(man: &Man, vao: usize) -> Vec<u32> {
        man.borrow().tinh_trang[vao].trang_trang.clone()
    }

    fn bam_chon_trang(man: &Man, h: &mut Khung, trang: &[u32]) {
        for (i, &t) in trang.iter().enumerate() {
            man.borrow_mut().bam_trang(t, if i == 0 { PhimPhu::default() } else { PhimPhu { ctrl: true, shift: false } }, true);
        }
        h.run_steps(2);
    }

    #[test]
    fn phim_b_o_goc_dich_gan_trang_trang_dang_xem_chua_scan_huy_hieu_b_ngay() {
        let d = thu_muc_mau("nhan_b_chua_scan", &[("a.pdf", 4)]);
        let (man, mut h) = man_da_nap(&d, 4);
        assert!(!man.borrow().loc_nhan.da_quet, "chưa Scan hướng");
        man.borrow_mut().sang_trang(2);
        h.run_steps(3);
        phim(&mut h, egui::Key::B);
        assert_eq!(duyet_nhan(&d, "a.pdf", 2), Some(NhanDuyet::Trang));
        assert_eq!(trang_bo(&man, 0), vec![2], "huy hiệu B hiện ngay, không đợi đọc lại đĩa");
        assert_eq!(man.borrow().so_trang_bo(), 1);
        assert!(man.borrow().toast.as_ref().is_some_and(|(t, _)| t.contains("a.3 được gán nhãn: Trắng")), "{:?}", man.borrow().toast);
        // B lần nữa: bỏ Trắng (như Tách)
        phim(&mut h, egui::Key::B);
        assert_eq!(trang_bo(&man, 0), Vec::<u32>::new());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phim_b_c_ap_cho_trang_chon_cot_thu_nho() {
        let d = thu_muc_mau("nhan_b_c_nhieu", &[("a.pdf", 5)]);
        let (man, mut h) = man_da_nap(&d, 5);
        bam_chon_trang(&man, &mut h, &[0, 2, 3]);
        phim(&mut h, egui::Key::B);
        assert_eq!(trang_bo(&man, 0), vec![0, 2, 3]);
        for t in [0, 2, 3] {
            assert_eq!(duyet_nhan(&d, "a.pdf", t), Some(NhanDuyet::Trang));
        }
        assert_eq!(duyet_nhan(&d, "a.pdf", 1), None);
        assert!(man.borrow().toast.as_ref().is_some_and(|(t, _)| t.starts_with("3 trang được gán nhãn")), "{:?}", man.borrow().toast);
        phim(&mut h, egui::Key::C);
        assert!(trang_bo(&man, 0).is_empty());
        for t in [0, 2, 3] {
            assert_eq!(duyet_nhan(&d, "a.pdf", t), Some(NhanDuyet::NoiDung));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ctrl_z_man_chinh_hoan_tac_phim_b_o_tat_ca() {
        let d = thu_muc_mau("nhan_ctrl_z", &[("a.pdf", 3)]);
        let (man, mut h) = man_da_nap(&d, 3);
        phim(&mut h, egui::Key::B);
        assert_eq!(trang_bo(&man, 0), vec![0]);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(3);
        assert!(trang_bo(&man, 0).is_empty());
        assert_eq!(duyet_nhan(&d, "a.pdf", 0), None, "kho cũng được trả lại");
        assert_eq!(man.borrow().loc_nhan.bang.dem_tick(&[true]).trang, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phim_b_o_tat_ca_roi_thuc_hien_bo_trang_khoi_file_ra() {
        let d = thu_muc_mau("nhan_thuc_hien", &[("a.pdf", 3)]);
        let man = man_chay_duoc(&d);
        let (man, mut h) = khung_thu(man, 1400.0, 900.0);
        cho_so_trang(&man, &mut h, 3);
        cho_den(&man, &mut h, "bảng nhãn đã nạp", |m| m.loc_nhan.id(0).is_some());
        phim(&mut h, egui::Key::B);
        bam_chay_cho_khung(&man, &mut h, false);
        assert!(matches!(man.borrow().hoi_chay, Some(Hop::ThucHien(_))), "nhãn B làm file có sửa, không còn Nghi chặn");
        let mut m = man.borrow_mut();
        ok_hop(&mut m);
        chay_xong(&mut m);
        let n = mupdf::pdf::PdfDocument::open(m.ds[0].1.to_str().unwrap()).unwrap().page_count().unwrap();
        assert_eq!(n, 2, "trang gán Trắng không có trong file ra");
        drop(m);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn quyet_dinh_o_luoi_khong_doc_lai_nen() {
        let d = thu_muc_da_quet("nhan_khong_doc_lai", &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        h.run_steps(3);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(man.borrow().loc_nhan.dem().0, 3);
        for _ in 0..10 {
            h.run_steps(1);
            let m = man.borrow();
            assert!(m.loc_nhan.nhan.is_none() && !m.loc_nhan.can_doc, "quyết định không xin đọc lại nền");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Kết quả đọc nền gửi trước khi gán nhãn về sau không được xoá nhãn vừa gán; file khác vẫn lấy từ đĩa.
    #[test]
    fn doc_nen_ve_muon_khong_de_nhan_vua_sua() {
        let d = thu_muc_mau("nhan_doc_muon", &[("a.pdf", 3), ("b.pdf", 3)]);
        let (man, mut h) = man_da_nap(&d, 3);
        let viec = man.borrow().ds.clone();
        let ch = Default::default();
        let phien_ban_gui = man.borrow().loc_nhan.bang.phien_ban;
        let cu = lo::doc_nghi_chi_tiet(crate::chung::kho::chung(), kho_xg::chung(), &viec, &ch);
        phim(&mut h, egui::Key::B);
        // Đổi nhãn file b ngoài màn (gói phiên / máy khác): kết quả đọc muộn phải nhận được
        let id_b = id_cua(&d.join("b.pdf"));
        kho_xg::ghi_duyet(&mut kho_xg::kho(), id_b, &kho_xg::DuyetFile { luc: 5, trang: [(1, kho_xg::DuyetTrang { nhan: Some(NhanDuyet::Trang), xac_nhan_xoay: false })].into_iter().collect() });
        let moi = lo::doc_nghi_chi_tiet(crate::chung::kho::chung(), kho_xg::chung(), &viec, &ch);
        {
            let mut m = man.borrow_mut();
            m.loc_nhan.ap_du_lieu(vec![0, 1], ch.clone(), phien_ban_gui, cu, |_| Vec::new());
            assert_eq!(m.loc_nhan.bang.trang_b(0), vec![0], "nhãn vừa gán còn sau kết quả đọc cũ");
            m.loc_nhan.ap_du_lieu(vec![0, 1], ch, phien_ban_gui, moi, |_| Vec::new());
            assert_eq!(m.loc_nhan.bang.trang_b(0), vec![0], "đọc muộn không đè nhãn vừa sửa");
            assert_eq!(m.loc_nhan.bang.trang_b(1), vec![1], "file không sửa lấy nhãn từ đĩa");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn go_b_o_o_so_trang_khong_gan_nhan() {
        let d = thu_muc_mau("nhan_go_chu", &[("a.pdf", 3), ("b.pdf", 3)]);
        let (man, mut h) = man_da_nap(&d, 3);
        h.get_by_label("Lọc trạng thái / số trang").click();
        h.run_steps(3);
        for k in [egui::Key::B, egui::Key::C] {
            h.key_press(k);
            h.run_steps(2);
        }
        assert!(trang_bo(&man, 0).is_empty());
        assert_eq!(duyet_cua(&d, "a.pdf", 0), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phim_b_c_co_modifier_khong_gan_nhan() {
        let d = thu_muc_mau("nhan_modifier", &[("a.pdf", 3)]);
        let (man, mut h) = man_da_nap(&d, 3);
        let id = id_cua(&d.join("a.pdf"));
        for (phu, k) in [
            (egui::Modifiers::COMMAND, egui::Key::C),
            (egui::Modifiers::CTRL, egui::Key::B),
            (egui::Modifiers::ALT, egui::Key::B),
            (egui::Modifiers::SHIFT, egui::Key::B),
        ] {
            h.key_press_modifiers(phu, k);
            h.run_steps(3);
        }
        assert!(trang_bo(&man, 0).is_empty());
        assert!(kho_xg::doc_duyet(&mut kho_xg::kho(), id).is_none_or(|f| f.trang.is_empty()), "DUYET_FILE không đổi");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phim_b_o_file_da_ghi_de_bi_chan_c_van_duoc() {
        let d = thu_muc_mau("nhan_da_ghi_de", &[("a.pdf", 2)]);
        let mut man = man_chay_duoc(&d);
        man.bo.tm.thao_tac = vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 90 }];
        man.bo.doi_chung();
        bam_chay_cho(&mut man, false);
        let Some(Hop::ThucHien(mut hop)) = man.hoi_chay.take() else { panic!("không có hộp Thực hiện") };
        hop.dat_che_do(CheDoLuu::GhiDe);
        man.xac_nhan_thuc_hien(hop);
        chay_xong(&mut man);
        assert!(man.bo.da_ghi_de, "file đang xem đã là kết quả ghi đè");
        // Đóng hộp kết quả (hộp đang mở thì phím tắt không chạy) và bỏ thông báo "đã ghi đè" còn lại từ lúc nạp lại file:
        // thông báo phải do chính phím B tạo ra, không phải dư âm (hết hạn sau vài giây khi máy tải)
        man.da_chay = None;
        let (man, mut h) = khung_thu(man, 1400.0, 900.0);
        cho_so_trang(&man, &mut h, 2);
        cho_den(&man, &mut h, "bảng nhãn đã nạp", |m| m.loc_nhan.id(0).is_some());
        assert!(man.borrow().bo.da_ghi_de, "khung hình không làm mất cờ đã ghi đè");
        assert_eq!(man.borrow().loc_nhan.id(0), man.borrow().bo.id_file, "bảng nhãn theo id hiện tại của file");
        let id = man.borrow().bo.id_file.unwrap();
        man.borrow_mut().toast = None;
        phim(&mut h, egui::Key::B);
        assert!(man.borrow().toast.as_ref().is_some_and(|(t, _)| t == DA_GHI_DE_THONG_BAO), "{:?}", man.borrow().toast);
        assert!(kho_xg::doc_duyet(&mut kho_xg::kho(), id).is_none_or(|f| f.trang.is_empty()), "không ghi nhãn Trắng cho file đã ghi đè");
        phim(&mut h, egui::Key::C);
        assert_eq!(kho_xg::doc_duyet(&mut kho_xg::kho(), id).and_then(|f| f.trang.get(&0).copied()).and_then(|t| t.nhan), None, "C không đổi gì khi trang đã là Nội dung");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Hoàn tác ở màn chính chỉ trả trang của bước, không xoá sửa ở trang khác sau đó (kể cả sửa từ lưới).
    #[test]
    fn ctrl_z_man_chinh_chi_tra_trang_cua_buoc_khong_xoa_sua_luoi_sau_do() {
        let d = thu_muc_mau("nhan_ctrl_z_trang", &[("a.pdf", 5)]);
        let (man, mut h) = man_da_nap(&d, 5);
        man.borrow_mut().sang_trang(1);
        h.run_steps(3);
        phim(&mut h, egui::Key::B);
        assert_eq!(trang_bo(&man, 0), vec![1]);
        // Sửa tiếp trang 3 cùng file bằng API của bảng (như duyệt ở lưới)
        {
            let mut m = man.borrow_mut();
            let k3 = KhoaTrang { vao: 0, trang: 3 };
            let doi = m.loc_nhan.bang.gan(LocXg::Trang, &[k3], &[k3], NhanDuyet::Trang);
            m.ghi_sua(&doi, true);
        }
        assert_eq!(trang_bo(&man, 0), vec![1, 3]);
        // Ctrl+Z lần 1 trả bước của lưới (trang 3), lần 2 trả bước của trang 1
        man.borrow_mut().hoan_tac_chinh();
        assert_eq!(trang_bo(&man, 0), vec![1]);
        man.borrow_mut().hoan_tac_chinh();
        assert!(trang_bo(&man, 0).is_empty());
        // Đảo thứ tự: bước B trang 1, rồi C trang 3 ghi trước, Ctrl+Z bước đầu không được xoá trang 3
        phim(&mut h, egui::Key::B);
        {
            let mut m = man.borrow_mut();
            let k3 = KhoaTrang { vao: 0, trang: 3 };
            let doi = m.loc_nhan.bang.gan(LocXg::Trang, &[k3], &[k3], NhanDuyet::Trang);
            // chỉ ghi kho + bảng, không để lại bước ở màn chính (như sửa từ lưới rồi bước đó đã hoàn tác bằng lịch sử lưới)
            m.ghi_sua(&doi, true);
            m.bo.bo_buoc_duyet_cuoi();
        }
        assert_eq!(trang_bo(&man, 0), vec![1, 3]);
        man.borrow_mut().hoan_tac_chinh();
        assert_eq!(trang_bo(&man, 0), vec![3], "chỉ trang 1 được trả; trang 3 sửa sau đó còn nguyên");
        assert_eq!(duyet_nhan(&d, "a.pdf", 3), Some(NhanDuyet::Trang));
        assert_eq!(duyet_nhan(&d, "a.pdf", 1), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nhan_trang_thai_ve_muon_khong_xoa_huy_hieu_b() {
        let d = thu_muc_mau("nhan_tt_muon", &[("a.pdf", 3)]);
        let (man, mut h) = man_da_nap(&d, 3);
        man.borrow_mut().doc_trang_thai();
        phim(&mut h, egui::Key::B);
        cho_den(&man, &mut h, "trạng thái nền về", |m| m.nhan_tt.is_none());
        assert_eq!(trang_bo(&man, 0), vec![0], "kết quả nền gửi trước lần gán không xoá huy hiệu B");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn doc_nen_the_he_ds_cu_bi_bo() {
        let a = thu_muc_mau("nhan_the_he_a", &[("a.pdf", 3)]);
        let b = thu_muc_mau("nhan_the_he_b", &[("b.pdf", 3)]);
        id_cua(&a.join("a.pdf"));
        kho_xg::ghi_duyet(&mut kho_xg::kho(), id_cua(&a.join("a.pdf")), &kho_xg::DuyetFile { luc: 3, trang: [(1, kho_xg::DuyetTrang { nhan: Some(NhanDuyet::Trang), xac_nhan_xoay: false })].into_iter().collect() });
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(a);
        let ctx = egui::Context::default();
        man.cap_nhat_nhan(&ctx);
        assert!(man.loc_nhan.nhan.is_some(), "đã gửi đọc ở thư mục A");
        let the_he_a = man.loc_nhan.the_he;
        man.mo_thu_muc(b.clone());
        assert!(man.loc_nhan.the_he > the_he_a);
        let het_han = Instant::now() + Duration::from_secs(10);
        while man.loc_nhan.id(0).is_none() && Instant::now() < het_han {
            man.cap_nhat_nhan(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(man.loc_nhan.id(0), Some(id_cua(&b.join("b.pdf"))));
        assert!(man.loc_nhan.bang.trang_b(0).is_empty(), "không có nhãn của thư mục A");
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn doi_tick_khong_doc_dia() {
        let d = thu_muc_da_quet("nhan_doi_tick", &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        assert_eq!(man.borrow().loc_nhan.dem(), (4, 2));
        man.borrow_mut().chon_chay[1] = false;
        for _ in 0..5 {
            h.run_steps(1);
            assert!(man.borrow().loc_nhan.nhan.is_none(), "đổi tick không đọc đĩa");
        }
        assert_eq!(man.borrow().loc_nhan.dem(), (2, 1), "số đếm chỉ tính file đã tick");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 2 000 file × 1 trang Trắng, chọn hết ở lưới Trắng + C: gom 1 lần khoá kho, 1 lần `day()` (chạy tay: `--ignored`).
    #[test]
    #[ignore = "nặng: tạo 2 000 PDF; chạy tay để đo ghi lô"]
    fn gan_c_ca_loat_2000_file_mot_lan_day() {
        let ten: Vec<String> = (0..2000).map(|i| format!("f{i:04}.pdf")).collect();
        let ds: Vec<(&str, usize)> = ten.iter().map(|t| (t.as_str(), 1)).collect();
        let d = thu_muc_mau("nhan_2000", &ds);
        let mut man = ManXoaGhim::default();
        man.mo_thu_muc(d.clone());
        let ctx = egui::Context::default();
        let het_han = Instant::now() + Duration::from_secs(300);
        while man.loc_nhan.id(1999).is_none() && Instant::now() < het_han {
            man.cap_nhat_nhan(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(man.loc_nhan.id(1999).is_some(), "bảng nhãn nạp xong");
        let ks: Vec<KhoaTrang> = (0..2000).map(|v| KhoaTrang { vao: v, trang: 0 }).collect();
        let doi = man.loc_nhan.bang.gan(LocXg::Trang, &ks, &ks, NhanDuyet::Trang);
        man.ghi_sua(&doi, false);
        let doi = man.loc_nhan.bang.gan(LocXg::Trang, &ks, &ks, NhanDuyet::NoiDung);
        let luc = Instant::now();
        man.ghi_sua(&doi, false);
        let thoi_gian = luc.elapsed();
        assert!(thoi_gian < Duration::from_secs(1), "ghi lô 2 000 file mất {thoi_gian:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Phím, menu chuột phải và hoàn tác ở lưới trang (bộ lọc Nghi trắng / Nghi xoay).
mod luoi_phim {
    use super::luoi_trang::khoa;
    use super::loc_trang::BoLoc;
    use super::nghi::{dem, duyet_cua, man_nghi, phim, thu_muc_da_quet, Khung, Man};
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, NhanDuyet};
    use egui_kittest::kittest::Queryable;

    fn man_hai_file(ten: &str, loc: BoLoc) -> (Man, Khung, PathBuf) {
        let d = thu_muc_da_quet(ten, &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        man.borrow_mut().dat_loc(loc);
        h.run_steps(3);
        (man, h, d)
    }

    fn phim_phu(h: &mut Khung, phu: egui::Modifiers, k: egui::Key) {
        h.key_press_modifiers(phu, k);
        h.run_steps(4);
    }

    fn dang_duyet(man: &Man) -> Vec<(usize, u32)> {
        man.borrow().muc_dang_duyet(false).iter().map(|m| (m.vao, m.trang)).collect()
    }

    #[test]
    fn luoi_nghi_trang_b_c_chi_chon_enter_ap_va_sang_trang_ke_mac_dinh_trang() {
        let (man, mut h, d) = man_hai_file("luoi_bc", BoLoc::NghiTrang);
        assert_eq!(dem(&man), (4, 2));
        assert_eq!(man.borrow().loc_nghi.chon_nhan, NhanDuyet::Trang, "mặc định chọn Trắng");
        phim(&mut h, egui::Key::C);
        assert_eq!(man.borrow().loc_nghi.chon_nhan, NhanDuyet::NoiDung);
        phim(&mut h, egui::Key::B);
        assert_eq!(man.borrow().loc_nghi.chon_nhan, NhanDuyet::Trang);
        phim(&mut h, egui::Key::C);
        assert_eq!(dem(&man), (4, 2), "B / C chỉ chọn nhãn, chưa áp");
        assert!(duyet_cua(&d, "a.pdf", 0).is_none());
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).0, 3);
        assert_eq!(duyet_cua(&d, "a.pdf", 0).unwrap().nhan, Some(NhanDuyet::NoiDung));
        assert_eq!(dang_duyet(&man), vec![(0, 3)], "sang trang còn cờ kế tiếp");
        assert_eq!(man.borrow().loc_nghi.chon_nhan, NhanDuyet::Trang, "sang trang kế: nhãn về mặc định Trắng");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(duyet_cua(&d, "a.pdf", 3).unwrap().nhan, Some(NhanDuyet::Trang));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_nghi_xoay_enter_xoay_de_xuat_roi_xac_nhan_c_ve_chieu_goc_r_xoay_tay() {
        let (man, mut h, d) = man_hai_file("luoi_xoay", BoLoc::NghiXoay);
        assert_eq!(dem(&man).1, 2);
        let xoay = |man: &Man| man.borrow().xoay_hien(0, 2);
        assert_eq!(xoay(&man), 0);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(xoay(&man), 270, "Enter lần đầu: xoay theo đề xuất");
        assert_eq!(dem(&man).1, 2, "chưa xác nhận thì còn cờ");
        phim(&mut h, egui::Key::C);
        assert_eq!(xoay(&man), 0, "C: về chiều gốc");
        phim(&mut h, egui::Key::R);
        assert_eq!(xoay(&man), 90, "R: xoay tay 90°");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).1, 1, "Enter khi đã chỉnh: xác nhận, hết cờ");
        assert_eq!(dang_duyet(&man), vec![(1, 2)], "sang trang kế");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_ctrl_z_va_ctrl_shift_z_hoan_tac_lam_lai_theo_bo_loc() {
        let (man, mut h, d) = man_hai_file("luoi_hoan_tac", BoLoc::NghiTrang);
        phim(&mut h, egui::Key::Enter);
        assert_eq!(dem(&man).0, 3);
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        assert_eq!(dem(&man).0, 4, "Ctrl+Z hoàn tác");
        assert!(duyet_cua(&d, "a.pdf", 0).is_none());
        phim_phu(&mut h, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        assert_eq!(dem(&man).0, 3, "Ctrl+Shift+Z làm lại");
        assert_eq!(duyet_cua(&d, "a.pdf", 0).unwrap().nhan, Some(NhanDuyet::Trang));
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        assert_eq!(dem(&man).0, 4);
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::Y);
        assert_eq!(dem(&man).0, 3, "Ctrl+Y làm lại");
        // Lịch sử theo bộ lọc: Nghi xoay không hoàn tác nhãn của Nghi trắng
        man.borrow_mut().dat_loc(BoLoc::NghiXoay);
        h.run_steps(3);
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::Z);
        assert_eq!(dem(&man).0, 3, "Nghi xoay chưa có bước nào để hoàn tác");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_mui_ten_home_end_page_chon_va_cuon_toi() {
        let (man, mut h, d) = man_hai_file("luoi_di_chuyen", BoLoc::NghiTrang);
        let ks = man.borrow().loc_nhan.thu_tu().to_vec();
        assert_eq!(ks, vec![khoa(0, 0), khoa(0, 3), khoa(1, 0), khoa(1, 3)]);
        let tieu_diem = |man: &Man| man.borrow().loc_nghi.chon.tieu_diem;
        assert_eq!(tieu_diem(&man), Some(ks[0]));
        phim(&mut h, egui::Key::ArrowRight);
        assert_eq!(tieu_diem(&man), Some(ks[1]));
        assert_eq!(man.borrow().loc_nghi.chon.so_luong(), 1, "không phím phụ: chọn riêng ô tới");
        phim(&mut h, egui::Key::End);
        assert_eq!(tieu_diem(&man), Some(ks[3]));
        phim(&mut h, egui::Key::Home);
        assert_eq!(tieu_diem(&man), Some(ks[0]));
        phim(&mut h, egui::Key::PageDown);
        assert!(tieu_diem(&man).is_some());
        phim(&mut h, egui::Key::PageUp);
        assert_eq!(tieu_diem(&man), Some(ks[0]), "Page Up về đầu khi chỉ có một hàng");
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::A);
        assert_eq!(man.borrow().loc_nghi.chon.so_luong(), 4, "Ctrl+A chọn hết");
        phim(&mut h, egui::Key::Escape);
        assert_eq!(man.borrow().loc_nghi.chon.so_luong(), 0, "Esc bỏ chọn");
        // Ctrl+Space bật / tắt ô tiêu điểm, không mở phóng to và không áp nhãn
        phim(&mut h, egui::Key::ArrowRight);
        let so_truoc = man.borrow().loc_nghi.chon.so_luong();
        phim_phu(&mut h, egui::Modifiers::COMMAND, egui::Key::Space);
        assert_ne!(man.borrow().loc_nghi.chon.so_luong(), so_truoc);
        assert!(man.borrow().phong_to.is_none());
        assert_eq!(dem(&man).0, 4);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn menu_chuot_phai_luoi_khong_co_index_split_xoa() {
        let (man, mut h, d) = man_hai_file("luoi_menu", BoLoc::NghiTrang);
        let o = man.borrow().loc_nghi.o_man[1];
        let p = o.1.center();
        h.hover_at(p);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(3);
        assert!(egui::Popup::is_any_open(&h.ctx), "menu chuột phải phải mở");
        assert_eq!(man.borrow().loc_nghi.chon.tieu_diem, Some(o.0), "bấm phải chọn ô dưới con trỏ");
        for cam in ["Index", "Split", "Xoá khỏi lưới", "Khôi phục"] {
            assert!(h.query_by_label_contains(cam).is_none(), "menu không được có mục {cam}");
        }
        h.get_by_label_contains("Giữ nội dung");
        h.get_by_label_contains("Xem lớn (Space");
        h.get_by_label_contains("Chọn tất cả");
        h.get_by_label_contains("Gán nhãn Trắng").click();
        h.run_steps(4);
        assert_eq!(duyet_cua(&d, "a.pdf", 3).unwrap().nhan, Some(NhanDuyet::Trang), "mục Trắng áp cho trang bấm phải");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn luoi_shift_r_xoay_180_trang_chon_ghi_xoay_rieng_file_khong_dang_xem() {
        use crate::chuc_nang::xoa_ghim::core::{thao_tac::LoaiThaoTac, vung::ApTrang};
        let (man, mut h, d) = man_hai_file("luoi_shift_r", BoLoc::NghiTrang);
        assert_eq!(man.borrow().chon, 0, "đang xem file a");
        man.borrow_mut().chon_o_nghi(khoa(1, 0));
        h.run_steps(2);
        phim_phu(&mut h, egui::Modifiers::SHIFT, egui::Key::R);
        let vf = kho_xg::doc_vung_file(&mut kho_xg::kho(), super::nghi::id_cua(&d.join("b.pdf"))).expect("ghi xoay riêng của file b");
        assert!(vf.thao_tac.iter().any(|t| t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(0) && t.gia_tri.rem_euclid(360) == 180), "{:?}", vf.thao_tac);
        assert!(man.borrow().bo.vf.thao_tac.is_empty(), "file đang xem không bị đụng");
        assert_eq!(man.borrow().xoay_hien(1, 0), 180);
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ===================================================================================================================
// Scan hướng chạy lại từ đầu: hỏi trước khi bỏ nhãn tay, dừng, không đụng kho Tách
// ===================================================================================================================

mod scan_lai {
    use super::nghi::{cho_den, duyet_cua, id_cua, man_nghi, phim, thu_muc_da_quet, Khung, Man};
    use super::loc_trang::BoLoc;
    use super::scan_huong::HopQuet;
    use crate::chung::pdf::cache_trang::TrangCache;
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, NhanDuyet};
    use crate::chuc_nang::xoa_ghim::core::quet::{FileQuet, GiaiDoan, PhienQuet};
    use egui_kittest::kittest::Queryable;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// Mở thư mục `d` (file chưa Scan, đã biết số trang).
    fn man_chua_scan(d: &Path, so_trang: usize) -> (Man, Khung) {
        let mut man = man_khong_but();
        man.mo_thu_muc(d.to_path_buf());
        man.ty_le = TyLe::CoDinh(0.5);
        let (man, mut h) = super::nghi::khung_nhanh(man, 1600.0, 900.0);
        cho_so_trang(&man, &mut h, so_trang);
        cho_den(&man, &mut h, "bảng nhãn đã nạp", |m| m.loc_nhan.id(0).is_some());
        (man, h)
    }

    fn cho_quet_xong(man: &Man, h: &mut Khung) {
        cho_den(man, h, "quét xong", |m| m.loc_nghi.quet_xong());
    }

    fn dong_hop_tien_do(man: &Man, h: &mut Khung) {
        h.get_by_label("Đóng").click();
        h.run_steps(3);
        assert!(man.borrow().loc_nghi.quet.is_none());
    }

    fn tien_do(man: &Man) -> crate::chuc_nang::xoa_ghim::core::quet::TienDo {
        man.borrow().loc_nghi.quet.as_ref().expect("hộp quét").tien.clone()
    }

    /// Kho Tách dùng chung cả tiến trình test nên chỉ so kết quả phân tích của đúng file đang quét.
    fn tach_co_phan_tich(id: crate::chung::kho::Id) -> bool {
        crate::chung::kho::chung().lock().unwrap().phan_tich(id).is_some()
    }

    #[test]
    fn scan_huong_lan_hai_khong_sua_tay_chay_lai_khong_hoi() {
        let d = thu_muc_mau("scan_lai_hai_lan", &[("a.pdf", 4)]);
        let (man, mut h) = man_chua_scan(&d, 4);
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        assert!(!man.borrow().loc_nghi.hoi_lam_lai, "chưa Scan lần nào: không hỏi");
        cho_quet_xong(&man, &mut h);
        let t1 = tien_do(&man);
        assert_eq!((t1.da_quet, t1.tong_trang, t1.dung_lai, t1.giai_doan), (4, 4, 0, GiaiDoan::Xong), "{t1:?}");
        dong_hop_tien_do(&man, &mut h);
        man.borrow_mut().dat_loc(BoLoc::TatCa);
        h.run_steps(3);
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        assert!(!man.borrow().loc_nghi.hoi_lam_lai, "không sửa tay: không hỏi");
        cho_quet_xong(&man, &mut h);
        let t2 = tien_do(&man);
        assert_eq!((t2.da_quet, t2.tong_trang, t2.dung_lai), (4, 4, 0), "lượt 2 chạy lại mọi trang: {t2:?}");
        assert!(!tach_co_phan_tich(id_cua(&d.join("a.pdf"))), "kết quả quét không ghi vào kho Tách");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Thư mục a, b (4 trang, đã có kết quả quét); trang 1 của a gán Trắng bằng phím B ở Gốc | Đích.
    fn man_co_nhan(ten: &str) -> (Man, Khung, PathBuf) {
        let d = thu_muc_da_quet(ten, &["a.pdf", "b.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        man.borrow_mut().sang_trang(1);
        h.run_steps(3);
        phim(&mut h, egui::Key::B);
        assert_eq!(duyet_cua(&d, "a.pdf", 1).and_then(|t| t.nhan), Some(NhanDuyet::Trang));
        (man, h, d)
    }

    #[test]
    fn scan_huong_co_nhan_tay_hoi_huy_giu_nguyen() {
        let (man, mut h, d) = man_co_nhan("scan_lai_huy");
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        h.get_by_label("Scan hướng lại từ đầu?");
        assert!(!man.borrow().loc_nghi.dang_quet(), "chưa chạy khi chưa đồng ý");
        h.get_by_label("Huỷ").click();
        h.run_steps(3);
        assert!(h.query_by_label("Scan hướng lại từ đầu?").is_none());
        assert!(!man.borrow().loc_nghi.dang_quet());
        assert_eq!(duyet_cua(&d, "a.pdf", 1).and_then(|t| t.nhan), Some(NhanDuyet::Trang), "nhãn còn nguyên");
        assert_eq!(man.borrow().tinh_trang[0].trang_trang, vec![1]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_huong_co_nhan_tay_dong_y_bo_nhan_va_chay_lai() {
        let (man, mut h, d) = man_co_nhan("scan_lai_dong_y");
        let (id_a, id_b) = (id_cua(&d.join("a.pdf")), id_cua(&d.join("b.pdf")));
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        h.get_by_label("Phân tích lại").click();
        h.run_steps(3);
        let duyet = kho_xg::doc_duyet(&mut kho_xg::kho(), id_a).expect("bản ghi rỗng có mốc vẫn còn");
        assert!(duyet.trang.is_empty() && duyet.luc > 0, "{duyet:?}");
        assert_eq!(man.borrow().tinh_trang[0].trang_trang, Vec::<u32>::new(), "huy hiệu B mất ngay");
        assert!(man.borrow().loc_nghi.dang_quet());
        cho_quet_xong(&man, &mut h);
        let t = tien_do(&man);
        assert_eq!((t.da_quet, t.tong_trang, t.dung_lai), (8, 8, 0), "{t:?}");
        assert_eq!(man.borrow().loc_nhan.dem_bo(), 0);
        let _ = kho_xg::doc_duyet(&mut kho_xg::kho(), id_b);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_huong_dong_y_chi_bo_nhan_file_da_quet() {
        let d = thu_muc_mau("scan_lai_chi_da_quet", &[("a.pdf", 4), ("b.pdf", 4)]);
        let (id_a, id_b) = (id_cua(&d.join("a.pdf")), id_cua(&d.join("b.pdf")));
        {
            let mut k = kho_xg::kho();
            // a đã Scan và có nhãn C; b chưa Scan lần nào nhưng có nhãn B
            let rong: Vec<_> = (0..4).map(|_| TrangCache::default()).collect();
            kho_xg::ghi_quet(&mut k, id_a, &rong);
            let nhan = |n| kho_xg::DuyetTrang { nhan: Some(n), xac_nhan_xoay: false };
            kho_xg::ghi_duyet(&mut k, id_a, &kho_xg::DuyetFile { luc: 5, trang: [(0, nhan(NhanDuyet::NoiDung))].into_iter().collect() });
            kho_xg::ghi_duyet(&mut k, id_b, &kho_xg::DuyetFile { luc: 5, trang: [(1, nhan(NhanDuyet::Trang))].into_iter().collect() });
        }
        let (man, mut h) = man_chua_scan(&d, 4);
        cho_den(&man, &mut h, "đọc xong nhãn cả hai file", |m| m.loc_nhan.id(1).is_some());
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        h.get_by_label("Phân tích lại").click();
        h.run_steps(3);
        assert!(duyet_cua(&d, "a.pdf", 0).is_none(), "file đã quét mất nhãn");
        assert_eq!(duyet_cua(&d, "b.pdf", 1).and_then(|t| t.nhan), Some(NhanDuyet::Trang), "file chưa quét giữ nhãn");
        cho_quet_xong(&man, &mut h);
        assert_eq!(duyet_cua(&d, "b.pdf", 1).and_then(|t| t.nhan), Some(NhanDuyet::Trang));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hop_hoi_scan_mo_phim_b_khong_gan_nhan() {
        let (man, mut h, d) = man_co_nhan("scan_lai_phim");
        man.borrow_mut().sang_trang(3);
        h.run_steps(3);
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        assert!(man.borrow().loc_nghi.hoi_lam_lai);
        phim(&mut h, egui::Key::B);
        assert!(duyet_cua(&d, "a.pdf", 3).is_none(), "B không lọt xuống màn khi hộp hỏi mở");
        assert!(man.borrow().loc_nghi.hoi_lam_lai);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gan_b_truoc_khi_scan_lan_dau_khong_hoi_va_giu_nhan() {
        let d = thu_muc_mau("scan_lai_b_truoc", &[("a.pdf", 4)]);
        let (man, mut h) = man_chua_scan(&d, 4);
        man.borrow_mut().sang_trang(2);
        h.run_steps(3);
        phim(&mut h, egui::Key::B);
        assert_eq!(duyet_cua(&d, "a.pdf", 2).and_then(|t| t.nhan), Some(NhanDuyet::Trang));
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        assert!(!man.borrow().loc_nghi.hoi_lam_lai, "file chưa quét lần nào: không hỏi");
        assert!(man.borrow().loc_nghi.dang_quet());
        cho_quet_xong(&man, &mut h);
        assert_eq!(duyet_cua(&d, "a.pdf", 2).and_then(|t| t.nhan), Some(NhanDuyet::Trang), "nhãn tay giữ qua lần Scan đầu");
        assert_eq!(man.borrow().tinh_trang[0].trang_trang, vec![2]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_huong_dong_y_lam_lai_xoa_lich_su_hoan_tac() {
        let (man, mut h, d) = man_co_nhan("scan_lai_hoan_tac");
        h.get_by_label("Scan hướng").click();
        h.run_steps(3);
        h.get_by_label("Phân tích lại").click();
        h.run_steps(3);
        cho_quet_xong(&man, &mut h);
        dong_hop_tien_do(&man, &mut h);
        man.borrow_mut().dat_loc(BoLoc::TatCa);
        h.run_steps(3);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(4);
        assert!(duyet_cua(&d, "a.pdf", 1).is_none(), "Ctrl+Z không trả nhãn đã bỏ");
        assert_eq!(man.borrow().tinh_trang[0].trang_trang, Vec::<u32>::new());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Phiên quét giữ ở bước đầu cho tới khi `tha` bật — để bấm Dừng khi chắc chắn còn đang chạy.
    fn man_dang_quet_giu(ten: &str) -> (Man, Khung, PathBuf, Arc<AtomicBool>) {
        let d = thu_muc_mau(ten, &[("a.pdf", 4)]);
        let (man, mut h) = man_chua_scan(&d, 4);
        let id = id_cua(&d.join("a.pdf"));
        let tha = Arc::new(AtomicBool::new(false));
        let t = tha.clone();
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let phien = PhienQuet::bat_dau(
            kho_xg::chung(),
            vec![FileQuet { pdf: d.join("a.pdf"), id }],
            &ch,
            Box::new(move |_| {
                while !t.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }),
        );
        // Chờ tới khi đã lập xong danh sách trang (callback đầu tiên đang bị giữ) rồi mới bấm Dừng
        for _ in 0..2000 {
            if phien.tien_do().giai_doan == GiaiDoan::DangQuet {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let tien = phien.tien_do();
        assert_eq!(tien.giai_doan, GiaiDoan::DangQuet);
        let bay_gio = std::time::Instant::now();
        man.borrow_mut().loc_nghi.quet = Some(HopQuet { phien, bat_dau: bay_gio, tien, vao: vec![0], cho_doc: false, ket_thuc: None, lan_doc: bay_gio, da_quet_lan_doc: 0 });
        h.run_steps(3);
        (man, h, d, tha)
    }

    fn kiem_tra_da_dung(man: &Man, h: &mut Khung, tha: &AtomicBool, bd: std::time::Instant) {
        tha.store(true, Ordering::SeqCst);
        cho_quet_xong(man, h);
        assert!(bd.elapsed() < Duration::from_secs(1), "dừng chậm: {:?}", bd.elapsed());
        let t = tien_do(man);
        assert_eq!(t.giai_doan, GiaiDoan::DaDung, "{t:?}");
        h.get_by_label("Đã dừng Scan hướng");
        h.get_by_label_contains("1 / 1 file chưa phân tích lại");
    }

    #[test]
    fn scan_huong_dang_chay_bam_dung_trong_hop() {
        let (man, mut h, d, tha) = man_dang_quet_giu("scan_lai_dung_hop");
        h.get_by_label("Scan hướng: đang phân tích trang (hướng, trang trắng)…");
        let bd = std::time::Instant::now();
        h.get_by_label("Dừng").click();
        h.run_steps(2);
        kiem_tra_da_dung(&man, &mut h, &tha, bd);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_huong_dang_chay_bam_lan_hai_la_dung() {
        let (man, mut h, d, tha) = man_dang_quet_giu("scan_lai_dung_api");
        let bd = std::time::Instant::now();
        man.borrow_mut().bam_scan_huong(&egui::Context::default());
        h.run_steps(2);
        assert!(!man.borrow().loc_nghi.hoi_lam_lai, "đang chạy thì bấm lại chỉ dừng");
        kiem_tra_da_dung(&man, &mut h, &tha, bd);
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Trạng thái chụp màn và bảng phím F1.
mod chup_va_tro_giup {
    use super::loc_trang::BoLoc;
    use super::nghi::{khung_nhanh, man_nghi, Man};
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn chup_co_trang_thai_mo_trang_va_mo_hoi_scan() {
        let d = chup::thu_muc_nghi();
        let (man, mut h) = man_nghi(&d, 4);
        let ctx = h.ctx.clone();
        chup::dat(&mut man.borrow_mut(), &ctx, "mo-trang");
        h.run_steps(3);
        assert_eq!(man.borrow().loc_nhan.loc, BoLoc::Trang);
        assert!(man.borrow().loc_nhan.dem_bo() >= 3, "bộ lọc Trắng có ít nhất 3 trang B");
        dat_lai_va_hoi(&man, &mut h, &ctx);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn dat_lai_va_hoi(man: &Man, h: &mut super::nghi::Khung, ctx: &egui::Context) {
        man.borrow_mut().dat_loc(BoLoc::TatCa);
        chup::dat(&mut man.borrow_mut(), ctx, "mo-hoi-scan");
        h.run_steps(3);
        assert!(man.borrow().loc_nghi.hoi_lam_lai, "hộp hỏi Scan hướng lại từ đầu đang mở");
    }

    #[test]
    fn tro_giup_f1_co_phim_luoi_va_b_c_tat_ca() {
        let mut man = ManXoaGhim::default();
        man.tro_giup = true;
        let (_man, h) = khung_nhanh(man, 1600.0, 900.0);
        let mut h = h;
        h.run_steps(3);
        for chu in ["Ctrl+Shift+Z", "Ctrl+A", "Shift+R", "Space"] {
            assert!(h.query_all_by_label_contains(chu).next().is_some(), "bảng phím thiếu {chu}");
        }
        assert!(h.query_all_by_label_contains("B Trắng").next().is_some(), "dòng B / C ở Gốc | Đích");
    }
}

/// Hộp phóng to dựng theo Tách: mở bằng bấm đúp ở Gốc / Đích / lưới, nhóm nút B C, Hoàn tác, Xoay, cột ảnh nhỏ, thông báo nổi.
mod phong_to_nhu_tach {
    use super::loc_trang::BoLoc;
    use super::luoi_trang::khoa;
    use super::nghi::{bam_dup, cho_den, duyet_cua, man_nghi, phim, thu_muc_da_quet, Khung, Man};
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
    use egui_kittest::kittest::Queryable;

    fn k_hop(man: &Man) -> Option<u32> {
        man.borrow().phong_to.as_ref().map(|p| p.k)
    }

    fn bam_nut(h: &mut Khung, ten: &str) {
        h.get_by_label(ten).click();
        h.run_steps(3);
    }

    fn ctrl_z(h: &mut Khung) {
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(4);
    }

    fn mo_o_tat_ca(ten: &str) -> (PathBuf, Man, Khung) {
        let d = thu_muc_da_quet(ten, &["a.pdf"]);
        let (man, mut h) = man_nghi(&d, 4);
        cho_anh_trang(&man, &mut h, 0);
        (d, man, h)
    }

    #[test]
    fn bam_dup_trang_goc_mo_hop_goc_bam_dup_trang_dich_mo_hop_dich() {
        let (d, man, mut h) = mo_o_tat_ca("pt_dup_goc_dich");
        let goc = o_trang_goc(&man, 0).center();
        bam_dup(&mut h, goc);
        assert_eq!(k_hop(&man), Some(khoa(0, 0)));
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.dich), Some(false), "mở từ Gốc");
        phim(&mut h, egui::Key::Escape);
        assert!(man.borrow().phong_to.is_none());
        let dich = man.borrow().o_dich_man.iter().find(|(t, _)| *t == 0).map(|x| x.1).expect("trang Đích đang thấy");
        bam_dup(&mut h, dich.center());
        assert_eq!(k_hop(&man), Some(khoa(0, 0)));
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.dich), Some(true), "mở từ Đích");
        phim(&mut h, egui::Key::Escape);
        assert!(man.borrow().phong_to.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bam_dup_len_vung_da_ve_khong_mo_hop() {
        let (d, man, mut h) = mo_o_tat_ca("pt_dup_vung");
        {
            let mut m = man.borrow_mut();
            m.chon_cong_cu(CongCu::XoaGhim);
            assert!(m.bo.them_ve((0.2, 0.2, 0.4, 0.4), LoaiVung::Xoa, &Muc::Chung(ApTrang::TatCa)));
        }
        h.run_steps(3);
        let o = o_trang_goc(&man, 0);
        let trong_vung = egui::pos2(o.left() + o.width() * 0.4, o.top() + o.height() * 0.4);
        bam_dup(&mut h, trong_vung);
        assert!(man.borrow().phong_to.is_none(), "bấm đúp trên vùng: không mở xem lớn");
        let ngoai = egui::pos2(o.left() + o.width() * 0.85, o.top() + o.height() * 0.85);
        bam_dup(&mut h, ngoai);
        assert_eq!(k_hop(&man), Some(khoa(0, 0)), "ngoài vùng vẫn mở");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nut_b_c_chon_nhan_enter_ap_cho_dung_trang_dang_xem_co_thong_bao_noi() {
        let (d, man, mut h) = mo_o_tat_ca("pt_b_c");
        phim(&mut h, egui::Key::Space);
        phim(&mut h, egui::Key::ArrowRight);
        assert_eq!(k_hop(&man), Some(khoa(0, 1)));
        bam_nut(&mut h, "B");
        assert_eq!(man.borrow().phong_to.as_ref().and_then(|p| p.chon_nhan), Some((khoa(0, 1), NhanDuyet::Trang)));
        assert!(!man.borrow().loc_nhan.trang_bo(0, 1), "nút B chỉ chọn, Enter mới áp");
        phim(&mut h, egui::Key::Enter);
        assert!(man.borrow().loc_nhan.trang_bo(0, 1));
        assert!(!man.borrow().loc_nhan.trang_bo(0, 0) && !man.borrow().loc_nhan.trang_bo(0, 2), "chỉ trang đang xem");
        assert_eq!(duyet_cua(&d, "a.pdf", 1).unwrap().nhan, Some(NhanDuyet::Trang));
        assert_eq!(k_hop(&man), Some(khoa(0, 2)), "sang trang kế");
        assert_eq!(man.borrow().bao_noi.as_ref().map(|b| b.0.as_str()), Some("a.2 được gán nhãn: Trắng"));
        phim(&mut h, egui::Key::ArrowLeft);
        phim(&mut h, egui::Key::C);
        phim(&mut h, egui::Key::Enter);
        assert!(!man.borrow().loc_nhan.trang_bo(0, 1), "C + Enter: về Nội dung");
        assert_eq!(man.borrow().bao_noi.as_ref().map(|b| b.0.as_str()), Some("a.2 được gán nhãn: Nội dung"));
        phim(&mut h, egui::Key::Escape);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn xoay_trong_hop_chi_trang_dang_xem_hoan_tac_nhu_man_chinh() {
        let (d, man, mut h) = mo_o_tat_ca("pt_xoay");
        phim(&mut h, egui::Key::Space);
        phim(&mut h, egui::Key::ArrowRight);
        phim(&mut h, egui::Key::R);
        let xoay = |t: u32| man.borrow().bo.bien_doi(t).xoay;
        assert_eq!((xoay(0), xoay(1), xoay(2), xoay(3)), (0, 90, 0, 0), "R chỉ xoay trang đang xem");
        assert_eq!(man.borrow().xoay_hien(0, 1), 90, "ảnh trong hộp theo góc xoay của trang");
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
        h.run_steps(3);
        assert_eq!((xoay(0), xoay(1)), (0, 270), "Shift+R xoay thêm 180°");
        ctrl_z(&mut h);
        assert_eq!(xoay(1), 90, "Ctrl+Z trong hộp hoàn tác 1 bước xoay của màn chính");
        assert!(man.borrow().phong_to.is_some());
        // Nút Xoay phải 90° (2 nút "Xoay": 90° rồi 180°)
        h.get_all_by_label("Xoay").next().unwrap().click();
        h.run_steps(3);
        assert_eq!((xoay(0), xoay(1), xoay(2)), (0, 180, 0));
        phim(&mut h, egui::Key::Escape);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dong_bang_esc_nut_x_va_bam_nen_mui_ten_dieu_huong_cot_anh_nho() {
        let (d, man, mut h) = mo_o_tat_ca("pt_dong_nav");
        phim(&mut h, egui::Key::Space);
        assert_eq!(k_hop(&man), Some(khoa(0, 0)));
        phim(&mut h, egui::Key::ArrowRight);
        phim(&mut h, egui::Key::ArrowRight);
        assert_eq!(k_hop(&man), Some(khoa(0, 2)));
        assert_eq!(man.borrow().trang, 2, "màn chính cuộn theo trang trong hộp");
        phim(&mut h, egui::Key::ArrowLeft);
        assert_eq!(k_hop(&man), Some(khoa(0, 1)));
        // Cột ảnh nhỏ: bấm để nhảy tới trang
        bam_nut(&mut h, "Xem trang a.4");
        assert_eq!(k_hop(&man), Some(khoa(0, 3)));
        phim(&mut h, egui::Key::ArrowRight);
        assert_eq!(k_hop(&man), Some(khoa(0, 3)), "hết danh sách: đứng yên");
        // + / − đổi nấc phóng
        let nac = man.borrow().phong_to.as_ref().map(|p| p.nac).unwrap();
        phim(&mut h, egui::Key::Plus);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.nac), Some(nac + 1));
        phim(&mut h, egui::Key::Minus);
        phim(&mut h, egui::Key::Minus);
        assert_eq!(man.borrow().phong_to.as_ref().map(|p| p.nac), Some(nac - 1));
        // ✕ đóng
        h.get_by_label("Đóng").click();
        h.run_steps(3);
        assert!(man.borrow().phong_to.is_none(), "nút ✕");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nghi_trang_trong_hop_nut_c_enter_tien_ve_cuoi_roi_ve_dau_hoan_tac_ngay_trong_hop() {
        let (d, man, mut h) = mo_o_tat_ca("pt_nghi_trang");
        man.borrow_mut().dat_loc(BoLoc::NghiTrang);
        cho_den(&man, &mut h, "lưới Nghi", |m| !m.loc_nghi.o_man.is_empty());
        let ds = man.borrow().loc_nhan.thu_tu().to_vec();
        assert_eq!(ds, vec![khoa(0, 0), khoa(0, 3)]);
        man.borrow_mut().chon_o_nghi(ds[1]);
        h.run_steps(2);
        phim(&mut h, egui::Key::Space);
        assert_eq!(k_hop(&man), Some(ds[1]));
        bam_nut(&mut h, "C");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(duyet_cua(&d, "a.pdf", 3).unwrap().nhan, Some(NhanDuyet::NoiDung), "nút C chọn Nội dung, Enter áp");
        assert_eq!(k_hop(&man), Some(ds[0]), "trang cuối duyệt xong → về đầu");
        assert_eq!(man.borrow().bao_noi.as_ref().map(|b| b.0.as_str()), Some("a.4 được gán nhãn: Nội dung"));
        ctrl_z(&mut h);
        assert!(duyet_cua(&d, "a.pdf", 3).is_none_or(|t| t.nhan.is_none()), "Ctrl+Z trong hộp trả trang về Nghi trắng");
        assert_eq!(man.borrow().loc_nhan.dem().0, 2);
        assert!(man.borrow().phong_to.is_some());
        phim(&mut h, egui::Key::Escape);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nghi_xoay_trong_hop_enter_hai_buoc_c_ve_chieu_goc() {
        let (d, man, mut h) = mo_o_tat_ca("pt_nghi_xoay");
        man.borrow_mut().dat_loc(BoLoc::NghiXoay);
        cho_den(&man, &mut h, "lưới Nghi xoay", |m| !m.loc_nghi.o_man.is_empty());
        phim(&mut h, egui::Key::Space);
        assert_eq!(k_hop(&man), Some(khoa(0, 2)));
        phim(&mut h, egui::Key::Enter);
        assert!(man.borrow().da_chinh(0, 2), "bước 1: xoay đề xuất");
        assert_eq!(man.borrow().xoay_hien(0, 2), 270);
        assert_eq!(man.borrow().loc_nhan.dem().1, 1, "chưa xác nhận: còn trong bộ lọc");
        bam_nut(&mut h, "C");
        assert_eq!(man.borrow().xoay_hien(0, 2), 0, "C: về chiều gốc");
        phim(&mut h, egui::Key::Enter);
        assert_eq!(man.borrow().loc_nhan.dem().1, 0, "bước 2: xác nhận → hết Nghi xoay");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mo_tu_nghi_trang_va_trang_bang_bam_dup_o_luoi_va_hop_trang_thai() {
        let (d, man, mut h) = mo_o_tat_ca("pt_luoi");
        for loc in [BoLoc::NghiTrang, BoLoc::NghiXoay] {
            man.borrow_mut().dat_loc(loc);
            cho_den(&man, &mut h, "lưới Nghi", |m| !m.loc_nghi.o_man.is_empty());
            let (k0, o0) = man.borrow().loc_nghi.o_man[0];
            bam_dup(&mut h, o0.center() - egui::vec2(0.0, 20.0));
            assert_eq!(k_hop(&man), Some(k0), "{loc:?}");
            assert!(man.borrow().phong_to.as_ref().is_some_and(|p| !p.dich));
            phim(&mut h, egui::Key::Escape);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn man_dau_khong_thanh_cong_cu_danh_sach_va_thanh_day_rieng() {
    use egui_kittest::kittest::Queryable;
    let (_, mut h) = khung_thu(ManXoaGhim::default(), 1600.0, 900.0);
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    h.get_by_role_and_label(egui::accesskit::Role::Link, "Trang chủ");
    assert!(h.query_by_label("Crop").is_none());
    assert!(h.query_by_label("Thực hiện (0)").is_none());
}

#[test]
fn man_dau_tab_di_qua_cac_nut_va_f1_mo_huong_dan() {
    let (man, mut h) = khung_thu(ManXoaGhim::default(), 1600.0, 900.0);
    h.run_steps(3);
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    let f1 = h.ctx.memory(|m| m.focused());
    assert!(f1.is_some(), "Tab đưa focus vào một widget của màn đầu");
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert_ne!(h.ctx.memory(|m| m.focused()), f1, "Tab tiếp: focus đổi, không bị bỏ");
    assert!(h.ctx.memory(|m| m.focused()).is_some());
    h.key_press(egui::Key::F1);
    h.run_steps(3);
    assert!(man.borrow().tro_giup, "F1 mở hướng dẫn");
}

#[test]
fn man_dau_mo_duong_dan_nhan_thu_muc_va_pdf_tu_choi_loai_khac() {
    let d = std::env::temp_dir().join(format!("dema4_xg_md_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let txt = d.join("a.txt");
    std::fs::write(&txt, b"x").unwrap();
    let mut m = ManXoaGhim::default();
    assert!(!m.mo_duong_dan(txt));
    assert!(!m.mo_duong_dan(d.join("khong_co")));
    assert!(!m.dang_mo());
    assert!(m.mo_duong_dan(d.clone()));
    assert!(m.dang_mo());
    let _ = std::fs::remove_dir_all(&d);
}
