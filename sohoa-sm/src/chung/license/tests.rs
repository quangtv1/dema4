use super::*;

fn thu_muc_tam(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_license_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn so_luot(ten: &str) -> (SoLuot, PathBuf) {
    let d = thu_muc_tam(ten);
    (SoLuot::moi(vec![d.join("a"), d.join("b")]), d)
}

fn may(han: u32, da_dung: u32, trang_thai: TrangThai) -> TrangThaiMay {
    TrangThaiMay { han, da_dung, trang_thai }
}

fn lan(cn: ChucNang) -> LanChay {
    LanChay { ma: "x".into(), cn, luc: String::new(), trang_thai: TrangThaiLan::DaChay }
}

#[test]
fn ma_may_chi_tu_id_he_dieu_hanh() {
    let a = ma_may_tu("4C4C4544-0035-3010-8052-B4C04F4E4B32");
    assert_eq!(a, ma_may_tu("4C4C4544-0035-3010-8052-B4C04F4E4B32"), "cùng ID → cùng mã");
    assert_ne!(a, ma_may_tu("khac"));
    let dung_mau = a.len() == 17 && a.starts_with("SM-") && a[3..].split('-').all(|n| n.len() == 4 && n.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
    assert!(dung_mau, "{a}");
    let d = thu_muc_tam("du_phong");
    let x = id_du_phong(&d);
    assert_eq!(x.len(), 32);
    assert_eq!(id_du_phong(&d), x, "lần 2 đọc lại đúng ID đã lưu");
}

#[test]
fn quyet_dinh_theo_tra_loi_ky() {
    use ChucNang::*;
    assert_eq!(quyet_dinh(true, Some(&may(2, 1, TrangThai::DungThu)), &[], Dem), QuyetDinh::Cho);
    assert_eq!(quyet_dinh(true, Some(&may(2, 2, TrangThai::DungThu)), &[], Dem), QuyetDinh::HetLuot(Dem));
    for cn in [Tach, MucLuc] {
        assert_eq!(quyet_dinh(true, Some(&may(2, 2, TrangThai::DungThu)), &[], cn), QuyetDinh::HetLuot(cn), "hạn mức chung: hết là hết mọi chức năng");
    }
    assert_eq!(quyet_dinh(false, None, &[lan(MucLuc), lan(Dem)], Tach), QuyetDinh::HetLuotOffline(Tach), "lần chưa xác nhận tính chung");
    assert_eq!(quyet_dinh(true, Some(&may(100, 0, TrangThai::Khoa)), &[], Dem), QuyetDinh::HetLuot(Dem), "Khoá còn lượt vẫn chặn");
    assert_eq!(quyet_dinh(true, Some(&may(2, 1, TrangThai::DungThu)), &[lan(Tach)], Dem), QuyetDinh::HetLuot(Dem), "lần chờ ghi của chức năng khác cũng cộng vào");
    assert_eq!(quyet_dinh(true, Some(&may(100, 5, TrangThai::DaCap)), &[lan(Dem)], Dem), QuyetDinh::Cho);
}

#[test]
fn may_chua_tung_duoc_tram_xac_nhan_khong_chay_offline() {
    use ChucNang::*;
    assert_eq!(quyet_dinh(true, None, &[], Dem), QuyetDinh::CanMangLanDau(Dem), "có trạm, chưa có trả lời ký → 0 lần offline");
    assert_eq!(quyet_dinh(true, None, &[lan(Tach)], BocTach), QuyetDinh::CanMangLanDau(BocTach));
    assert_eq!(quyet_dinh(false, None, &[], Dem), QuyetDinh::Cho, "bản không có trạm (dev) giữ luật 2 lần offline");
    assert_eq!(quyet_dinh(true, Some(&may(100, 0, TrangThai::DaCap)), &[lan(Dem)], Dem), QuyetDinh::Cho, "đã kích hoạt: vẫn được 2 lần offline");
}

#[test]
fn so_luot_chi_luu_1_noi_o_goc_du_lieu() {
    assert_eq!(SoLuot::mac_dinh().noi, vec![crate::chung::du_lieu_an::goc_du_lieu().to_path_buf()]);
}

#[test]
fn quyet_dinh_offline() {
    use ChucNang::*;
    assert_eq!(quyet_dinh(false, None, &[], Dem), QuyetDinh::Cho);
    assert_eq!(quyet_dinh(false, None, &[lan(Dem)], Dem), QuyetDinh::Cho);
    assert_eq!(quyet_dinh(false, None, &[lan(Dem), lan(Dem)], Dem), QuyetDinh::HetLuotOffline(Dem));
    assert_eq!(quyet_dinh(false, None, &[lan(Dem), lan(Dem)], Tach), QuyetDinh::HetLuotOffline(Tach), "luật offline tính chung");
    // Có trả lời ký nhưng 2 lần chưa được trạm xác nhận (mất mạng) → chặn dù hạn mức lớn
    assert_eq!(quyet_dinh(true, Some(&may(100, 0, TrangThai::DaCap)), &[lan(Dem), lan(Dem)], Dem), QuyetDinh::HetLuotOffline(Dem));
}

#[test]
fn dat_cho_va_hoan() {
    let (s, _) = so_luot("dat_cho");
    let a = s.dat_cho(ChucNang::Tach);
    assert_eq!(a.ma.len(), 32);
    assert_eq!(s.cho_ghi().len(), 1, "đặt chỗ đã tính ngay");
    s.xong(&a.ma, false);
    assert!(s.cho_ghi().is_empty(), "không có kết quả → hoàn lượt");
    let b = s.dat_cho(ChucNang::Dem);
    s.xong(&b.ma, true);
    assert_eq!(s.cho_ghi().iter().map(|l| (&l.ma, l.trang_thai.clone())).collect::<Vec<_>>(), [(&b.ma, TrangThaiLan::DaChay)]);
    let c = s.dat_cho(ChucNang::Dem); // giả app chết, không gọi xong()
    let doc_lai = SoLuot::moi(s.noi.clone());
    assert!(doc_lai.cho_ghi().iter().any(|l| l.ma == c.ma), "đặt chỗ sót lại vẫn tính");
}

#[test]
fn so_luot_hai_noi_va_xac_nhan_dung_ma() {
    let (s, d) = so_luot("hai_noi");
    let a = s.dat_cho(ChucNang::Dem);
    s.xong(&a.ma, true);
    let b = s.dat_cho(ChucNang::Tach);
    s.xong(&b.ma, true);
    std::fs::remove_file(d.join("a").join("license_so_luot.json")).unwrap();
    assert_eq!(SoLuot::moi(s.noi.clone()).cho_ghi().len(), 2, "xoá 1 nơi vẫn đủ");
    std::fs::write(d.join("b").join("license_so_luot.json"), b"hong").unwrap();
    let s2 = SoLuot::moi(s.noi.clone());
    assert!(s2.cho_ghi().is_empty() || s2.cho_ghi().len() == 2, "file hỏng bị bỏ qua, không panic");
    let (s, _) = so_luot("xac_nhan");
    let a = s.dat_cho(ChucNang::Dem);
    s.xong(&a.ma, true);
    let b = s.dat_cho(ChucNang::Dem);
    s.xong(&b.ma, true);
    s.da_xac_nhan(std::slice::from_ref(&a.ma));
    assert_eq!(s.cho_ghi().iter().map(|l| l.ma.clone()).collect::<Vec<_>>(), [b.ma.clone()], "chỉ xoá đúng mã đã xác nhận");
    let tl = TraLoiKy { du_lieu: "{\"x\":1}".into(), chu_ky: "abc".into() };
    s.luu_tra_loi(&tl);
    assert_eq!(SoLuot::moi(s.noi.clone()).tra_loi(), Some(tl));
}

/// Mã máy thật của máy đang chạy: đọc được ID hệ điều hành, 2 lần gọi ra cùng mã.
#[test]
fn ma_may_that_on_dinh() {
    assert!(id_he_dieu_hanh().is_some_and(|s| !s.trim().is_empty()), "đọc được ID hệ điều hành");
    assert_eq!(ma_may(), ma_may());
    println!("Mã máy: {}", ma_may());
}

#[test]
fn trang_thai_la_coi_la_khoa() {
    assert_eq!(trang_thai_tu_ma("dung_thu"), TrangThai::DungThu);
    assert_eq!(trang_thai_tu_ma("da_cap"), TrangThai::DaCap);
    assert_eq!(trang_thai_tu_ma("khoa"), TrangThai::Khoa);
    assert_eq!(trang_thai_tu_ma("abc"), TrangThai::Khoa);
    assert_eq!(trang_thai_tu_ma(""), TrangThai::Khoa);
}

mod kiem_tra {
    use super::super::*;
    use crate::chung::tram::KhoGia;
    use std::sync::atomic::Ordering::SeqCst;
    use std::time::{Duration, Instant};

    fn cho(kt: &KiemTra) {
        kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    }

    fn chay(kt: &KiemTra, cn: ChucNang) -> bool {
        match kt.bat_dau(cn) {
            Ok(l) => {
                kt.ket_thuc(&l, true);
                cho(kt);
                true
            }
            Err(_) => false,
        }
    }

    #[test]
    fn may_moi_cho_2_lan_roi_chan() {
        let kho = Arc::new(KhoGia::moi(2));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        assert!(chay(&kt, ChucNang::Dem) && chay(&kt, ChucNang::Tach), "Đếm 1 + Tách 1 = 2 lượt chung");
        assert_eq!(kt.bat_dau(ChucNang::MucLuc).unwrap_err(), QuyetDinh::HetLuot(ChucNang::MucLuc));
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::HetLuot(ChucNang::Dem));
        assert_eq!(kho.da_dung(), 2);
    }

    #[test]
    fn quyet_dinh_khong_goi_mang() {
        let kho = Arc::new(KhoGia::moi(2));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app(); // kích hoạt (có trả lời ký) rồi mới đo
        cho(&kt);
        let goi = kho.so_goi.load(SeqCst);
        let t = Instant::now();
        for _ in 0..100 {
            assert_eq!(kt.quyet_dinh(ChucNang::Dem), QuyetDinh::Cho);
        }
        assert_eq!(kho.so_goi.load(SeqCst), goi);
        assert!(t.elapsed() < Duration::from_millis(200), "{:?}", t.elapsed());
    }

    #[test]
    fn thoat_giua_chung_van_bi_tinh() {
        let kho = Arc::new(KhoGia::moi(2));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app(); // máy đã kích hoạt, sau đó mất mạng
        cho(&kt);
        kho.mat_mang.store(true, SeqCst);
        let _bo_do = kt.bat_dau(ChucNang::Tach).unwrap(); // app chết giữa chừng: không ket_thuc
        let kt2 = KiemTra::moi(Some(kho.clone()), SoLuot::moi(kt.chung.so.noi.clone()), kt.chung.ma.clone(), "PC".into(), "AA".into(), Box::new(|| ("?".into(), "?".into())));
        assert_eq!(kt2.chung.so.cho_ghi().len(), 1);
        kho.mat_mang.store(false, SeqCst);
        kt2.mo_app();
        cho(&kt2);
        assert_eq!(kho.da_dung(), 1, "lần bỏ dở gửi trạm khi mở lại");
        assert!(kt2.chung.so.cho_ghi().is_empty());
    }

    #[test]
    fn dung_khong_co_ket_qua_hoan_luot() {
        let kho = Arc::new(KhoGia::moi(2));
        let kt = KiemTra::gia(kho.clone());
        for _ in 0..5 {
            let l = kt.bat_dau(ChucNang::Dem).unwrap();
            kt.ket_thuc(&l, false);
        }
        cho(&kt);
        assert_eq!((kho.da_dung(), kho.so_goi.load(SeqCst)), (0, 1), "chỉ 1 lần hỏi trạm (chưa có trả lời ký), không ghi lượt nào");
    }

    #[test]
    fn dung_co_ket_qua_tinh_luot() {
        let kho = Arc::new(KhoGia::moi(2));
        let kt = KiemTra::gia(kho.clone());
        assert!(chay(&kt, ChucNang::Tach));
        assert_eq!(kho.da_dung(), 1);
        assert!(kt.chung.so.cho_ghi().is_empty(), "trạm xác nhận → xoá khỏi sổ");
    }

    #[test]
    fn timeout_khong_dem_trung() {
        let kho = Arc::new(KhoGia::moi(5));
        let kt = KiemTra::gia(kho.clone());
        kho.loi_sau_ghi.store(true, SeqCst);
        assert!(chay(&kt, ChucNang::Dem));
        assert_eq!(kt.chung.so.cho_ghi().len(), 1, "lỗi → giữ lại để gửi lại");
        kt.mo_app();
        cho(&kt);
        assert_eq!(kho.da_dung(), 1, "gửi lại cùng mã lần không cộng thêm");
        assert!(kt.chung.so.cho_ghi().is_empty());
    }

    #[test]
    fn luot_ma_moi_gui_lo_rieng_va_gui_sau_luot_cu() {
        let kho = Arc::new(KhoGia::moi(10));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        kho.mat_mang.store(true, SeqCst);
        // Offline chỉ chạy được TOI_DA_OFFLINE lần: KySo chạy trước Đếm nhưng lô Đếm đi trước
        for cn in [ChucNang::KySo, ChucNang::Dem] {
            assert!(chay(&kt, cn));
        }
        kho.mat_mang.store(false, SeqCst);
        kho.cac_lo.lock().unwrap().clear();
        kt.mo_app();
        cho(&kt);
        let lo = kho.cac_lo.lock().unwrap().clone();
        assert_eq!(lo, vec![vec![ChucNang::Dem], vec![ChucNang::KySo]], "mỗi lô một loại mã, lượt cũ đi trước");
        assert_eq!(kho.da_dung(), 2);
    }

    #[test]
    fn tram_cu_tu_choi_ma_moi_khong_chan_luot_cu() {
        let kho = Arc::new(KhoGia::moi(10));
        kho.tu_choi_ma_moi.store(true, SeqCst);
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        kho.mat_mang.store(true, SeqCst);
        for cn in [ChucNang::KySo, ChucNang::Dem] {
            assert!(chay(&kt, cn));
        }
        kho.mat_mang.store(false, SeqCst);
        kt.mo_app();
        cho(&kt);
        assert_eq!(kho.da_dung(), 1, "lượt Đếm vẫn được ghi dù trạm từ chối mã mới");
        let con: Vec<_> = kt.chung.so.cho_ghi().iter().map(|l| l.cn).collect();
        assert_eq!(con, [ChucNang::KySo], "lượt mã mới ở lại sổ để gửi khi trạm nâng cấp");
        kho.tu_choi_ma_moi.store(false, SeqCst);
        kt.mo_app();
        cho(&kt);
        assert_eq!(kho.da_dung(), 2);
        assert!(kt.chung.so.cho_ghi().is_empty());
    }

    #[test]
    fn mot_luong_gui() {
        let mut k = KhoGia::moi(100);
        k.cho = Duration::from_millis(30);
        let kho = Arc::new(k);
        let kt = KiemTra::gia(kho.clone());
        // Chưa được trạm xác nhận thì tối đa 2 lần liên tiếp (luật offline)
        for _ in 0..2 {
            let l = kt.bat_dau(ChucNang::Dem).unwrap();
            kt.ket_thuc(&l, true);
        }
        kt.mo_app();
        kt.thong_ke("thong_ke_dem", |_| serde_json::json!({}));
        cho(&kt);
        assert_eq!(kho.dong_thoi_toi_da.load(SeqCst), 1);
        assert_eq!(kho.da_dung(), 2);
        assert_eq!(kt.quyet_dinh(ChucNang::Dem), QuyetDinh::Cho, "đã xác nhận → chạy tiếp được");
        assert_eq!(*kho.thong_ke_da_gui.lock().unwrap(), ["thong_ke_dem"]);
    }

    #[test]
    fn ip_doc_lai_moi_loi_goi() {
        use std::sync::atomic::AtomicUsize;
        let kho = Arc::new(KhoGia::moi(9));
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let d = std::env::temp_dir().join(format!("dema4_kiem_tra_ip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let kt = KiemTra::moi(Some(kho.clone()), SoLuot::moi(vec![d]), "SM-0000-0000-0002".into(), "PC".into(), "AA".into(), Box::new(move || (format!("10.0.0.{}", n2.fetch_add(1, SeqCst) + 1), "?".into())));
        kt.mo_app();
        kt.mo_app();
        cho(&kt);
        assert_eq!(*kho.ip.lock().unwrap(), ["10.0.0.1", "10.0.0.2"]);
    }

    #[test]
    fn khoa_sau_lan_chay_ke() {
        let kho = Arc::new(KhoGia::moi(100));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        *kho.trang_thai.lock().unwrap() = "khoa"; // Sao Mai khoá sau khi app đã hỏi trạm
        assert!(chay(&kt, ChucNang::Dem), "chưa biết bị khoá → lần này vẫn chạy");
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::HetLuot(ChucNang::Dem));
    }

    #[test]
    fn khoa_offline_van_khoa() {
        let kho = Arc::new(KhoGia::moi(100));
        let kt = KiemTra::gia(kho.clone());
        *kho.trang_thai.lock().unwrap() = "khoa";
        kt.mo_app();
        cho(&kt);
        kho.mat_mang.store(true, SeqCst);
        let kt2 = KiemTra::moi(Some(kho.clone()), SoLuot::moi(kt.chung.so.noi.clone()), kt.chung.ma.clone(), "PC".into(), "AA".into(), Box::new(|| ("?".into(), "?".into())));
        kt2.mo_app();
        cho(&kt2);
        assert_eq!(kt2.quyet_dinh(ChucNang::Tach), QuyetDinh::HetLuot(ChucNang::Tach), "trả lời ký Khoá lưu đĩa, mất mạng vẫn chặn");
    }

    /// Xoá / sửa câu trả lời ký trên đĩa không mở thêm lượt: có trạm thì hỏi trạm trước khi quyết định.
    #[test]
    fn xoa_tra_loi_tren_dia_khong_vuot_han() {
        let kho = Arc::new(KhoGia::moi(0));
        let kt = KiemTra::gia(kho.clone());
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::HetLuot(ChucNang::Dem));
        assert_eq!(kho.so_goi.load(SeqCst), 1, "hỏi trạm đúng 1 lần, lần sau dùng trả lời đã có");
        assert!(kt.bat_dau(ChucNang::Tach).is_err());
        assert_eq!(kho.so_goi.load(SeqCst), 1);
    }

    /// Máy chưa từng được trạm xác nhận + mất mạng: không chạy lần nào (xoá file license rồi chặn mạng không thêm được lượt).
    #[test]
    fn may_chua_kich_hoat_mat_mang_bi_chan() {
        let kho = Arc::new(KhoGia::moi(10));
        kho.mat_mang.store(true, SeqCst);
        let kt = KiemTra::gia(kho.clone());
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::CanMangLanDau(ChucNang::Dem));
        // Có mạng lại → hỏi trạm (nút Kiểm tra lại) → chạy được
        kho.mat_mang.store(false, SeqCst);
        let _ = kt.kiem_tra_lai().recv_timeout(Duration::from_secs(5));
        assert!(chay(&kt, ChucNang::Dem));
    }

    /// Đã kích hoạt → xoá file license → mở lại khi mất mạng: mất câu trả lời ký nên bị chặn (kẽ hở xoá file đã đóng);
    /// có mạng lại → Kiểm tra lại → hỏi trạm → chạy được.
    #[test]
    fn da_kich_hoat_xoa_file_license_roi_mat_mang_bi_chan() {
        let kho = Arc::new(KhoGia::moi(10));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        assert_eq!(kt.quyet_dinh(ChucNang::Dem), QuyetDinh::Cho, "đã kích hoạt");
        for d in &kt.chung.so.noi {
            let _ = std::fs::remove_file(d.join(TEN_FILE));
        }
        kho.mat_mang.store(true, SeqCst);
        let kt2 = KiemTra::moi(Some(kho.clone()), SoLuot::moi(kt.chung.so.noi.clone()), kt.chung.ma.clone(), "PC".into(), "AA".into(), Box::new(|| ("?".into(), "?".into())));
        assert_eq!(kt2.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::CanMangLanDau(ChucNang::Dem));
        kho.mat_mang.store(false, SeqCst);
        let _ = kt2.kiem_tra_lai().recv_timeout(Duration::from_secs(5));
        assert_eq!(kt2.quyet_dinh(ChucNang::Dem), QuyetDinh::Cho);
    }

    /// Đã kích hoạt rồi mất mạng: vẫn được đúng 2 lần offline.
    #[test]
    fn da_kich_hoat_mat_mang_van_cho_2_lan() {
        let kho = Arc::new(KhoGia::moi(10));
        let kt = KiemTra::gia(kho.clone());
        kt.mo_app();
        cho(&kt);
        kho.mat_mang.store(true, SeqCst);
        assert!(chay(&kt, ChucNang::Dem) && chay(&kt, ChucNang::Dem));
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::HetLuotOffline(ChucNang::Dem));
    }

    #[test]
    fn khong_co_tram_chi_2_lan() {
        let d = std::env::temp_dir().join(format!("dema4_kiem_tra_khong_tram_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let kt = KiemTra::moi(None, SoLuot::moi(vec![d]), "SM-0000-0000-0003".into(), "PC".into(), "AA".into(), Box::new(|| ("?".into(), "?".into())));
        assert!(chay(&kt, ChucNang::Dem) && chay(&kt, ChucNang::Dem));
        assert_eq!(kt.bat_dau(ChucNang::Dem).unwrap_err(), QuyetDinh::HetLuotOffline(ChucNang::Dem));
        assert!(!kt.thong_ke("thong_ke_dem", |_| serde_json::json!({})));
    }
}

#[test]
fn ma_scan_canon_di_roi_ve_va_doc_duoc_tu_so_luot() {
    assert_eq!(ChucNang::ScanCanon.ma(), "scan_canon");
    assert_eq!(ChucNang::tu_ma("scan_canon"), Some(ChucNang::ScanCanon));
    assert!(ChucNang::ScanCanon.la_ma_moi());
    assert!(![ChucNang::Dem, ChucNang::Tach, ChucNang::MucLuc, ChucNang::BocTach, ChucNang::XoaGhim].iter().any(|c| c.la_ma_moi()));
    let (so, d) = so_luot("scan_canon");
    let l = so.dat_cho(ChucNang::ScanCanon);
    so.xong(&l.ma, true);
    let doc_lai = SoLuot::moi(vec![d.join("a"), d.join("b")]);
    assert_eq!(doc_lai.cho_ghi().iter().map(|l| l.cn).collect::<Vec<_>>(), [ChucNang::ScanCanon]);
    assert_eq!(doc_lai.so_cho_la(), 0, "không bị coi là chức năng lạ");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ma_ky_so_di_roi_ve_va_doc_duoc_tu_so_luot() {
    assert_eq!(ChucNang::KySo.ma(), "ky_so");
    assert_eq!(ChucNang::tu_ma("ky_so"), Some(ChucNang::KySo));
    assert!(ChucNang::KySo.la_ma_moi());
    assert!(![ChucNang::Dem, ChucNang::Tach, ChucNang::MucLuc, ChucNang::BocTach, ChucNang::XoaGhim].iter().any(|c| c.la_ma_moi()));
    let (so, d) = so_luot("ky_so");
    let l = so.dat_cho(ChucNang::KySo);
    so.xong(&l.ma, true);
    let doc_lai = SoLuot::moi(vec![d.join("a"), d.join("b")]);
    assert_eq!(doc_lai.cho_ghi().iter().map(|l| l.cn).collect::<Vec<_>>(), [ChucNang::KySo]);
    assert_eq!(doc_lai.so_cho_la(), 0, "không bị coi là chức năng lạ");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn lan_chay_chuc_nang_la_cua_ban_moi_duoc_giu_va_tinh_vao_gioi_han_offline() {
    let (so, d) = so_luot("cn_la");
    let la = serde_json::json!({ "lan": [{ "ma": "m1", "cn": "chuc_nang_moi", "luc": "2026-11-25 10:00:00", "trang_thai": "da_chay", "them": 1 }], "tra_loi": null });
    for n in ["a", "b"] {
        std::fs::create_dir_all(d.join(n)).unwrap();
        std::fs::write(d.join(n).join(TEN_FILE), la.to_string()).unwrap();
    }
    // Bản này không biết "chuc_nang_moi": không gửi trạm, nhưng không được bỏ khi ghi lại sổ
    assert!(so.cho_ghi().is_empty());
    assert_eq!(so.so_cho_la(), 1);
    let l = so.dat_cho(ChucNang::Tach);
    so.xong(&l.ma, true);
    so.da_xac_nhan(&[l.ma.clone()]);
    for n in ["a", "b"] {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join(n).join(TEN_FILE)).unwrap()).unwrap();
        assert_eq!(v["lan"].as_array().unwrap().len(), 1, "{n}: mục lạ còn sau đọc – sửa – ghi");
        assert_eq!(v["lan"][0], la["lan"][0], "{n}: giữ nguyên từng trường");
    }
    // Tính vào giới hạn offline: 1 lạ + 1 đang chờ = đủ 2 → chặn
    assert_eq!(quyet_dinh_so(false, None, so.cho_ghi().len() as u32 + so.so_cho_la(), ChucNang::Dem), QuyetDinh::Cho);
    let l2 = so.dat_cho(ChucNang::Dem);
    so.xong(&l2.ma, true);
    assert_eq!(quyet_dinh_so(false, None, so.cho_ghi().len() as u32 + so.so_cho_la(), ChucNang::Dem), QuyetDinh::HetLuotOffline(ChucNang::Dem));
    let _ = std::fs::remove_dir_all(&d);
}
