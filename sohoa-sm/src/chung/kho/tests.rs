use super::*;

fn tam(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_kho2_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn bt(so: u32, luc: u64) -> BanTach {
    BanTach {
        so_trang: so,
        nhan: [(1, Nhan::Index), (3, Nhan::Trang)].into_iter().collect(),
        xoay: [(2, Xoay { goc: 90, xac_nhan: true })].into_iter().collect(),
        duyet: [(3, 1)].into_iter().collect(),
        thu_tu: Vec::new(),
        luc,
        chu_ky: 7,
        bia_mo: false,
    }
}

fn trang(n: usize) -> Vec<TrangCache> {
    vec![TrangCache::default(); n]
}

#[test]
fn ghi_doc_ban_sau_thang_bo_phan_tich_mo_lai() {
    let d = tam("dung");
    let f = d.join("kho.bin");
    let mut k = Kho::mo(&f).unwrap();
    k.ghi_tach((1, 10), &bt(3, 1)).unwrap();
    k.ghi_tach((1, 10), &bt(3, 2)).unwrap();
    k.ghi_phan_tich((1, 10), &trang(3));
    k.ghi_phan_tich((2, 20), &trang(5));
    assert_eq!(k.phan_tich((2, 20)).unwrap().len(), 5, "đọc được trước khi ghi xuống đĩa");
    k.day().unwrap();
    k.bo_phan_tich((2, 20));
    k.day().unwrap();
    drop(k);
    let mut k = Kho::mo(&f).unwrap();
    assert_eq!(k.tach((1, 10)), Some(bt(3, 2)), "bản sau thắng");
    assert_eq!(k.phan_tich((1, 10)).unwrap().len(), 3);
    assert!(k.phan_tich((2, 20)).is_none(), "đã bỏ");
    assert_eq!((k.so_hong, k.so_khoa()), (0, 1), "chỉ còn PDF (1,10)");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mat_dien_ghi_do_va_hong_giua_file_khong_mat_phan_con_lai() {
    let d = tam("hong");
    let f = d.join("kho.bin");
    let mut k = Kho::mo(&f).unwrap();
    for i in 0..5u64 {
        k.ghi_tach((i, i), &bt(3, i)).unwrap();
    }
    drop(k);
    // Hỏng 1 byte trong bản ghi thứ 2
    let mut b = std::fs::read(&f).unwrap();
    let mot = (b.len() - 8) / 5;
    b[8 + mot + 20] ^= 0xFF;
    // Ghi dở ở cuối (mất điện)
    b.extend(&DAU_BAN_GHI);
    b.extend([TACH, 200, 0]);
    std::fs::write(&f, &b).unwrap();
    let mut k = Kho::mo(&f).unwrap();
    assert_eq!(k.so_hong, 1, "1 bản ghi hỏng giữa (đuôi ghi dở quá ngắn để là bản ghi → chỉ cắt)");
    for i in [0u64, 2, 3, 4] {
        assert_eq!(k.tach((i, i)), Some(bt(3, i)), "bản ghi {i} sau chỗ hỏng vẫn đọc");
    }
    assert!(k.tach((1, 1)).is_none());
    assert_eq!(std::fs::metadata(&f).unwrap().len() as usize, b.len() - 7, "cắt đuôi ghi dở");
    k.ghi_tach((9, 9), &bt(2, 9)).unwrap();
    drop(k);
    assert_eq!(Kho::mo(&f).unwrap().tach((9, 9)), Some(bt(2, 9)), "ghi tiếp sau khi cắt");
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn ghi_loi_giu_trong_bo_nho_thu_lai_duoc() {
    use std::os::unix::fs::PermissionsExt;
    let d = tam("day");
    let f = d.join("kho.bin");
    let mut k = Kho::mo(&f).unwrap();
    k.ghi_tach((1, 1), &bt(3, 1)).unwrap();
    // Ổ không ghi được: mở lại file chỉ đọc để giả lập lỗi ghi
    k.doc = Some(std::fs::File::open(&f).unwrap());
    assert!(k.ghi_tach((2, 2), &bt(3, 2)).is_err());
    assert_eq!(k.tach((2, 2)), Some(bt(3, 2)), "vẫn còn trong bộ nhớ");
    k.doc = Some(std::fs::OpenOptions::new().read(true).write(true).open(&f).unwrap());
    k.day().unwrap();
    drop(k);
    let k2 = Kho::mo(&f);
    assert_eq!(k2.unwrap().tach((2, 2)), Some(bt(3, 2)), "thử lại thành công");
    let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nen_giu_ban_moi_nhat_co_bak() {
    let d = tam("nen");
    let f = d.join("kho.bin");
    let mut k = Kho::mo(&f).unwrap();
    for luc in 0..50u64 {
        k.ghi_tach((1, 1), &bt(3, luc)).unwrap();
    }
    k.ghi_phan_tich((2, 2), &trang(4));
    k.nen().unwrap();
    assert!(f.with_extension("bak").exists());
    assert_eq!((k.so_ban_ghi, k.tach((1, 1)).unwrap().luc), (2, 49), "1 Tách + 1 phân tích");
    k.ghi_tach((3, 3), &bt(1, 1)).unwrap();
    drop(k);
    let mut k = Kho::mo(&f).unwrap();
    assert_eq!((k.so_ban_ghi, k.tach((1, 1)).unwrap().luc, k.phan_tich((2, 2)).unwrap().len(), k.tach((3, 3)).is_some()), (3, 49, 4, true));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn id_theo_bang_duong_dan_id_that_phat_hien_file_thay_giu_thoi_diem() {
    let d = tam("id");
    let pdf = d.join("a.pdf");
    crate::chung::thu_nghiem::tao_pdf(&pdf, 2);
    let mut k = Kho::mo(&d.join("kho.bin")).unwrap();
    let id = k.id_cua(&pdf).unwrap();
    let so = k.so_ban_ghi;
    assert_eq!((k.id_cua(&pdf), k.so_ban_ghi), (Some(id), so), "lần 2 tra bảng, không đọc PDF, không ghi");
    // Thay nội dung, giữ kích thước + thời điểm sửa
    let md = std::fs::metadata(&pdf).unwrap();
    let mut b = std::fs::read(&pdf).unwrap();
    let n = b.len();
    b[n - 3] ^= 0x01;
    std::fs::write(&pdf, &b).unwrap();
    std::fs::File::options().write(true).open(&pdf).unwrap().set_modified(md.modified().unwrap()).unwrap();
    assert_eq!(k.id_cua(&pdf), Some(id), "bảng đường dẫn không biết file đã bị thay");
    let that = k.id_that(&pdf).unwrap();
    assert_ne!(that, id, "id thật phát hiện");
    assert_eq!(k.id_cua(&pdf), Some(that), "bảng đường dẫn cập nhật theo id thật");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn khoa_chi_1_noi_giu_nha_khi_dong() {
    let d = tam("khoa");
    let f = d.join("app.lock");
    let giu = thu_khoa(&f).unwrap().expect("giữ được");
    assert!(thu_khoa(&f).unwrap().is_none(), "nơi thứ 2 không giữ được");
    drop(giu);
    assert!(thu_khoa(&f).unwrap().is_some(), "nhả khi đóng (kể cả tắt đột ngột)");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mo_lai_file_cap_nhat_lan_cuoi_thay_don_khong_xoa() {
    let d = tam("lan_cuoi");
    let pdf = d.join("a.pdf");
    crate::chung::thu_nghiem::tao_pdf(&pdf, 2);
    let k = std::sync::Mutex::new(Kho::mo(&d.join("kho.bin")).unwrap());
    let id = ids_cua_trong(&k, std::slice::from_ref(&pdf))[0].unwrap();
    k.lock().unwrap().ghi_tach(id, &bt(2, 1)).unwrap();
    // Giả lập: lần thấy đầu cách đây 2 năm
    {
        let mut g = k.lock().unwrap();
        let kh = khoa_duong_dan(&pdf);
        let cu = DauFile { lan_cuoi: 1, ..g.duong_dan[&kh] };
        g.ghi_duong_dan(kh, cu);
    }
    assert_eq!(ids_cua_trong(&k, std::slice::from_ref(&pdf))[0], Some(id), "mở lại");
    let mot_nam = 365 * 86_400_000;
    assert_eq!(k.lock().unwrap().don(bay_gio_ms() - mot_nam).unwrap(), 0, "vừa thấy lại → không dọn");
    assert!(k.lock().unwrap().tach(id).is_some());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mat_kho_giua_luc_don_dung_ban_sao() {
    let d = tam("mat_kho");
    let f = d.join("kho.bin");
    let mut k = Kho::mo(&f).unwrap();
    k.ghi_tach((1, 1), &bt(3, 5)).unwrap();
    k.nen().unwrap();
    drop(k);
    std::fs::remove_file(&f).unwrap();
    assert_eq!(Kho::mo(&f).unwrap().tach((1, 1)).map(|b| b.luc), Some(5), "kho mất → khôi phục từ .bak");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn kho_bo_nho_bao_loi_khi_luu() {
    let mut k = Kho::bo_nho();
    assert!(k.ghi_tach((1, 1), &bt(1, 1)).is_err(), "không có file → báo lỗi, không giả vờ đã lưu");
}

#[test]
fn don_bo_pdf_lau_khong_thay_giu_pdf_moi_thay() {
    let d = tam("don");
    let mut k = Kho::mo(&d.join("kho.bin")).unwrap();
    k.ghi_duong_dan(1, DauFile { kich_thuoc: 10, sua_giay: 1, id: (1, 10), lan_cuoi: 100 });
    k.ghi_duong_dan(2, DauFile { kich_thuoc: 20, sua_giay: 1, id: (2, 20), lan_cuoi: 5_000 });
    for id in [(1, 10), (2, 20)] {
        k.ghi_tach(id, &bt(3, 1)).unwrap();
        k.ghi_phan_tich(id, &trang(3));
        k.ghi_boc(id, Path::new("/x/boc_tach.jsonl"));
        k.ghi_khac(crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::XOA_GHIM_TACH, id, b"lan xoa");
    }
    assert_eq!(k.don(1_000).unwrap(), 1);
    assert!(k.tach((1, 10)).is_none() && k.phan_tich((1, 10)).is_none() && k.boc((1, 10)).is_none());
    assert!(k.tach((2, 20)).is_some() && k.boc((2, 20)).is_some());
    let xg = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::XOA_GHIM_TACH;
    assert!(k.khac(xg, (1, 10)).is_none() && k.khac(xg, (2, 20)).is_some(), "lần xoá ghim đi theo id: PDF lâu không thấy thì dọn");
    drop(k);
    let mut k = Kho::mo(&d.join("kho.bin")).unwrap();
    assert_eq!((k.so_khoa(), k.duong_dan.len(), k.tach((2, 20)).is_some()), (1, 1, true), "mở lại vẫn đúng");
    let _ = std::fs::remove_dir_all(&d);
}

/// Mở kho 100.000 / 1.000.000 PDF (mỗi PDF: phân tích 20 trang + Tách + đường dẫn).
/// Chạy: DEMA4_DO=<thư mục tạm> [DEMA4_SO_FILE=1000000] cargo test --release -- --ignored do_kho_lon --nocapture
#[test]
#[ignore = "đo hiệu năng"]
fn do_kho_lon() {
    use std::time::Instant;
    let goc = PathBuf::from(std::env::var("DEMA4_DO").expect("DEMA4_DO"));
    let n: u64 = std::env::var("DEMA4_SO_FILE").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    let mau = goc.join("mau");
    std::fs::create_dir_all(&mau).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&mau.join("mau.pdf"), 20);
    let trang = crate::chuc_nang::tach_van_ban::core::phien::phan_tich_thu_muc(&mau, &Default::default(), &|_, _| {}).ho_so.remove(0).trang;
    let f = goc.join("kho.bin");
    let t = Instant::now();
    let mut k = Kho::mo(&f).unwrap();
    for i in 0..n {
        k.ghi_phan_tich((i, i), &trang);
        k.them(TACH, (i, i), &bt(20, i).ma_hoa());
        k.ghi_duong_dan(i.wrapping_mul(0x9E37_79B9_7F4A_7C15), DauFile { kich_thuoc: i, sua_giay: 1, id: (i, i), lan_cuoi: 1 });
        if i % 10_000 == 0 {
            k.day().unwrap();
        }
    }
    k.day().unwrap();
    println!("DO|ghi|{:.2} s", t.elapsed().as_secs_f64());
    drop(k);
    println!("DO|dung_luong|{:.1} MB", std::fs::metadata(&f).unwrap().len() as f64 / 1e6);
    let rss = || {
        let o = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().unwrap_or(0) / 1024
    };
    let truoc = rss();
    let t = Instant::now();
    let mut k = Kho::mo(&f).unwrap();
    let _ = (rss, truoc);
    let bo_nho = k.chi_muc.capacity() * (std::mem::size_of::<(Id, ViTri)>() + 1) + k.duong_dan.capacity() * (std::mem::size_of::<(u64, DauFile)>() + 1);
    println!("DO|mo|{:.2} s ({} khoá, {} đường dẫn, chỉ mục ~{} MB)", t.elapsed().as_secs_f64(), k.so_khoa(), k.duong_dan.len(), bo_nho / 1_000_000);
    let t = Instant::now();
    let mut thay = 0;
    for i in (0..n).step_by((n / 100_000).max(1) as usize) {
        thay += k.phan_tich((i, i)).is_some() as usize + k.tach((i, i)).is_some() as usize;
    }
    println!("DO|tra_100000|{:.2} s ({thay})", t.elapsed().as_secs_f64());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn ban_ghi_loai_khac_ghi_mo_lai_nen_giu_rong_la_bo() {
    let d = tam("khac");
    let f = d.join("kho_xg.bin");
    let mut k = Kho::mo(&f).unwrap();
    k.ghi_khac(5, (1, 10), b"vung a");
    k.ghi_khac(5, (1, 10), b"vung b");
    k.ghi_khac(7, (2, 20), b"nhat ky");
    k.ghi_khac(6, (3, 0), b"thu muc");
    assert_eq!(k.khac(5, (1, 10)).as_deref(), Some(&b"vung b"[..]), "đọc được trước khi đẩy xuống đĩa");
    k.day().unwrap();
    k.ghi_khac(6, (3, 0), &[]);
    k.day().unwrap();
    drop(k);
    let mut k = Kho::mo(&f).unwrap();
    assert_eq!(k.khac(5, (1, 10)).as_deref(), Some(&b"vung b"[..]));
    assert_eq!(k.khac(7, (2, 20)).as_deref(), Some(&b"nhat ky"[..]));
    assert_eq!(k.khac(6, (3, 0)), None, "nội dung rỗng = đã bỏ");
    assert_eq!(k.khoa_khac(5), vec![(1, 10)]);
    let truoc = k.dung_luong();
    k.nen().unwrap();
    assert!(k.dung_luong() < truoc);
    assert_eq!(k.khac(5, (1, 10)).as_deref(), Some(&b"vung b"[..]), "nén giữ bản mới nhất");
    drop(k);
    let mut k = Kho::mo(&f).unwrap();
    assert_eq!(k.khac(7, (2, 20)).as_deref(), Some(&b"nhat ky"[..]));
    assert_eq!(k.so_hong, 0);
}

#[test]
fn mo_chi_doc_doc_duoc_khong_ghi_khong_sua_file() {
    let d = tam("chi_doc");
    let f = d.join("kho_xg.bin");
    assert!(Kho::mo_chi_doc(&f).unwrap().khac(5, (1, 1)).is_none());
    assert!(!f.exists(), "chỉ đọc không tạo file");
    let mut k = Kho::mo(&f).unwrap();
    k.ghi_khac(5, (1, 1), b"x");
    k.day().unwrap();
    drop(k);
    // Đuôi ghi dở: chỉ đọc không cắt
    std::fs::OpenOptions::new().append(true).open(&f).unwrap().write_all(&DAU_BAN_GHI).unwrap();
    let truoc = std::fs::read(&f).unwrap();
    let mut k = Kho::mo_chi_doc(&f).unwrap();
    assert_eq!(k.khac(5, (1, 1)).as_deref(), Some(&b"x"[..]));
    k.ghi_khac(5, (1, 1), b"y");
    assert!(k.day().is_err());
    assert!(k.nen().is_err(), "còn phần chưa lưu được → báo lỗi, không viết lại");
    drop(k);
    assert_eq!(std::fs::read(&f).unwrap(), truoc);
}

#[test]
fn don_khac_bo_theo_dieu_kien_va_id_con_song() {
    let d = tam("don_khac");
    let mut k = Kho::mo(&d.join("kho_xg.bin")).unwrap();
    k.ghi_khac(5, (1, 1), b"giu");
    k.ghi_khac(5, (2, 2), b"bo");
    assert_eq!(k.don_khac(|_, id, _| id == (1, 1)).unwrap(), 1);
    assert!(k.khac(5, (2, 2)).is_none());
    assert!(k.khac(5, (1, 1)).is_some());
    let mut t = Kho::mo(&d.join("kho_tach.bin")).unwrap();
    t.ghi_duong_dan(9, DauFile { kich_thuoc: 1, sua_giay: 1, id: (1, 1), lan_cuoi: 5_000 });
    t.ghi_duong_dan(8, DauFile { kich_thuoc: 1, sua_giay: 1, id: (2, 2), lan_cuoi: 100 });
    assert_eq!(t.id_con_song(1_000), [(1, 1)].into_iter().collect());
}

#[test]
fn thu_tu_trang_ma_hoa_khu_hoi_va_ban_ghi_cu_van_doc_duoc() {
    let cu = bt(3, 1);
    // Không đổi thứ tự: không thêm byte nào, bản ghi giống hệt định dạng trước
    let b_cu = cu.ma_hoa();
    assert_eq!(BanTach::giai_ma(&b_cu), Some(cu.clone()));
    let moi = BanTach { thu_tu: vec![3, 1, 2], ..cu.clone() };
    let b_moi = moi.ma_hoa();
    assert_eq!(b_moi.len(), b_cu.len() + 4 + 3 * 4);
    assert_eq!(BanTach::giai_ma(&b_moi), Some(moi));
    // Phần thứ tự cụt → bản ghi hỏng, không đọc nửa vời
    assert_eq!(BanTach::giai_ma(&b_moi[..b_moi.len() - 2]), None);
}

#[test]
fn chu_ky_doi_khi_doi_thu_tu_va_giu_nguyen_khi_thu_tu_goc() {
    let (n, x, d) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let goc = chu_ky_tach(&n, &x, &d);
    assert_eq!(chu_ky_tach_thu_tu(&n, &x, &d, &[1, 2, 3]), goc);
    assert_eq!(chu_ky_tach_thu_tu(&n, &x, &d, &[]), goc);
    assert_ne!(chu_ky_tach_thu_tu(&n, &x, &d, &[2, 1, 3]), goc);
}
