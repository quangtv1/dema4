use super::*;

const TC: Nhom = Nhom::Loc(Loc::TatCa);

fn td(nhan: Nhan, nghi_trang: bool, nghi_xoay: Option<u16>) -> Option<NhanTuDong> {
    Some(NhanTuDong { nhan, nghi_trang, nghi_xoay, nghi_tach: false })
}

/// 2 hồ sơ: a (6 trang), b (4 trang). a.2 Index, a.4 Trắng, a.5 Nghi trắng, a.6 Nghi xoay 180, b.2 Nghi xoay 90.
fn bang() -> BangTrang {
    let mut trang = Vec::new();
    for (h, n) in [(0u32, 6u32), (1, 4)] {
        for so in 1..=n {
            trang.push(TrangMeta { ho_so: h, so, dung_luong: 1000 - so * 10 + h, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: td(Nhan::NoiDung, false, None), sua: Sua::default() });
        }
    }
    trang[1].tu_dong = td(Nhan::Index, false, None);
    trang[3].tu_dong = td(Nhan::Trang, false, None);
    trang[4].tu_dong = td(Nhan::NoiDung, true, None);
    trang[5].tu_dong = td(Nhan::NoiDung, false, Some(180));
    trang[7].tu_dong = td(Nhan::NoiDung, false, Some(90));
    trang[9].tu_dong = None;
    BangTrang::moi(vec!["a.pdf".into(), "b/b.pdf".into()], trang)
}

fn dem_lai(b: &BangTrang) -> Dem {
    let mut d = Dem::default();
    b.trang.iter().for_each(|t| d.cong(Dem::cua(t), 1));
    d
}

#[test]
fn nhan_hai_lop_ket_qua_toi_muon_khong_de_sua_tay() {
    let mut b = bang();
    b.gan(TC, &[9], &[], Nhan::Index);
    assert_eq!(b.trang[9].nhan(), Nhan::Index);
    // Kết quả phân tích trang 9 tới sau: nhãn dùng vẫn là sửa tay
    b.dat_tu_dong(9, NhanTuDong { nhan: Nhan::Trang, nghi_trang: false, nghi_xoay: None, nghi_tach: false });
    assert_eq!(b.trang[9].nhan(), Nhan::Index);
    // Đổi ngưỡng chỉ đổi trang chưa sửa tay
    b.dat_tu_dong(4, NhanTuDong { nhan: Nhan::Trang, nghi_trang: false, nghi_xoay: None, nghi_tach: false });
    assert_eq!(b.trang[4].nhan(), Nhan::Trang);
    assert_eq!(b.tong, dem_lai(&b));
    assert_eq!(b.tong.trang, 2);
}

#[test]
fn gan_bat_tat_va_split_chi_ap_trang_noi_dung() {
    let mut b = bang();
    assert_eq!(b.gan(TC, &[0, 1], &[], Nhan::Index), 1, "a.2 đã Index → chỉ a.1 đổi");
    assert_eq!(b.gan(TC, &[0, 1], &[], Nhan::Index), 2, "cả 2 đã Index → bỏ");
    assert_eq!((b.trang[0].nhan(), b.trang[1].nhan()), (Nhan::NoiDung, Nhan::NoiDung));
    assert_eq!(b.gan(TC, &[2, 3], &[], Nhan::Split), 1, "a.4 Trắng không nhận Split");
    assert_eq!(b.trang[3].nhan(), Nhan::Trang);
    assert_eq!(b.gan(TC, &[2, 3], &[], Nhan::Split), 1, "bấm lại → bỏ Split");
    assert_eq!(b.trang[2].nhan(), Nhan::NoiDung);
    assert_eq!(b.gan(TC, &[3], &[], Nhan::NoiDung), 1);
    assert_eq!(b.trang[3].nhan(), Nhan::NoiDung);
    assert_eq!(b.buoc_ke(TC, false), Some("bỏ nhãn 1 trang"));
    assert!(b.chua_luu);
    assert_eq!(b.tong, dem_lai(&b));
}

#[test]
fn loc_sap_xoa_khoi_phuc() {
    let mut b = bang();
    assert_eq!(b.thu_tu(Loc::Index, None, Sap::ThuTu), [1]);
    assert_eq!(b.thu_tu(Loc::NghiTrang, None, Sap::ThuTu), [4]);
    assert_eq!(b.thu_tu(Loc::NghiXoay, None, Sap::ThuTu), [5, 7]);
    assert_eq!(b.thu_tu(Loc::TatCa, Some(1), Sap::ThuTu), [6, 7, 8, 9]);
    // Dung lượng: a.n = 1000-10n, b.n = 1001-10n → hoà thứ tự ổn định
    assert_eq!(b.thu_tu(Loc::TatCa, None, Sap::DungLuongTang)[..4], [5, 4, 3, 9]);
    assert_eq!(b.thu_tu(Loc::TatCa, None, Sap::DungLuongGiam)[..2], [6, 0]);
    // Xoá Index + Nghi trắng + Nghi xoay: bỏ nhãn, ẩn, không đếm; cờ Nghi xoay giữ để Khôi phục hiện lại
    assert_eq!(b.xoa(TC, &[1, 4, 7], &[]), 3);
    assert_eq!(b.tong.index, 0);
    assert_eq!(b.tong.nghi_trang, 0);
    assert_eq!(b.tong.nghi_xoay, 1);
    assert_eq!(b.tong.da_xoa, 3);
    assert_eq!(b.tong.hien, 7);
    assert!(!b.thu_tu(Loc::TatCa, None, Sap::ThuTu).contains(&1));
    // Kết quả phân tích tới sau không làm hiện lại trang đã xoá
    b.dat_tu_dong(1, NhanTuDong { nhan: Nhan::Index, nghi_trang: false, nghi_xoay: None, nghi_tach: false });
    assert!(b.trang[1].da_xoa() && b.trang[1].nhan() == Nhan::NoiDung);
    // Khôi phục chỉ trong hồ sơ đang lọc
    assert_eq!(b.khoi_phuc(TC, Some(1), &[]), 1);
    assert_eq!(b.tong.nghi_xoay, 2, "b.2 hiện lại với cờ");
    assert_eq!(b.khoi_phuc(TC, None, &[]), 2);
    assert_eq!(b.trang[1].nhan(), Nhan::NoiDung, "khôi phục giữ nhãn hiện tại");
    assert_eq!(b.tong, dem_lai(&b));
}

#[test]
fn duyet_nghi_trang_va_tu_sang_trang_ke() {
    let mut b = bang();
    b.dat_tu_dong(0, NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false });
    b.dat_tu_dong(8, NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false });
    let tt = b.thu_tu(Loc::NghiTrang, None, Sap::ThuTu);
    assert_eq!(tt, [0, 4, 8]);
    assert_eq!(b.duyet_nghi_trang(&[4], &[4], Nhan::Trang), 1);
    assert_eq!(ke_tiep(&tt, 4, |k| b.trang[k as usize].nghi_trang()), Some(8));
    assert_eq!(b.duyet_nghi_trang(&[8], &[8], Nhan::NoiDung), 1);
    assert!(b.trang[8].sua.co & CO_GIU_NOI_DUNG != 0 && b.trang[8].nhan() == Nhan::NoiDung);
    assert_eq!(ke_tiep(&tt, 8, |k| b.trang[k as usize].nghi_trang()), Some(0), "vòng lại đầu");
    assert_eq!(b.duyet_nghi_trang(&[0, 4], &[], Nhan::Index), 1, "a.5 đã duyệt → bỏ qua");
    assert_eq!(ke_tiep(&tt, 0, |k| b.trang[k as usize].nghi_trang()), None);
    // Đổi ngưỡng sau khi duyệt: trang đã giữ nội dung không gắn cờ lại
    b.dat_tu_dong(8, NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false });
    assert!(!b.trang[8].nghi_trang());
    // Ctrl+Z trong nhóm Nghi trắng trả lại cờ + nhãn
    b.hoan_tac(Nhom::Loc(Loc::NghiTrang)).unwrap();
    b.hoan_tac(Nhom::Loc(Loc::NghiTrang)).unwrap();
    assert!(b.trang[0].nghi_trang() && b.trang[8].nghi_trang());
    assert_eq!(b.tong, dem_lai(&b));
}

#[test]
fn nghi_xoay_dat_de_xuat_chinh_xac_nhan() {
    let mut b = bang();
    let nx = Nhom::Loc(Loc::NghiXoay);
    assert_eq!(b.viec_enter_xoay(&[5]), EnterXoay::XoayDeXuat);
    b.xoay_de_xuat(nx, &[5], &[5]);
    b.xoay_de_xuat(nx, &[5], &[5]);
    assert_eq!(b.trang[5].sua.goc, 180, "đặt, không cộng dồn");
    assert_eq!(b.trang[5].nghi_xoay(), Some(180), "vẫn trong danh sách");
    assert_eq!(b.viec_enter_xoay(&[5]), EnterXoay::XacNhan);
    b.xoay(nx, &[5], &[5], 90, false);
    assert_eq!(b.trang[5].sua.goc, 270);
    b.ve_chieu_goc(nx, &[5], &[5]);
    assert_eq!(b.trang[5].sua.goc, 0);
    b.xac_nhan_xoay(nx, &[5], &[5]);
    assert_eq!(b.trang[5].nghi_xoay(), None);
    // Xác nhận ở 0°: đổi độ tin cậy không gắn cờ lại; lưu dòng `;0;xac_nhan`
    b.dat_tu_dong(5, NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: Some(90), nghi_tach: false });
    assert_eq!(b.trang[5].nghi_xoay(), None);
    assert_eq!(b.bang_xoay()["a.pdf"][&6], Xoay { goc: 0, xac_nhan: true });
    // Lẫn trang có / không cờ: Enter chỉ xét trang có cờ, R áp mọi trang
    assert_eq!(b.viec_enter_xoay(&[0, 7]), EnterXoay::XoayDeXuat);
    assert_eq!(b.xoay_de_xuat(nx, &[0, 7], &[]), 1);
    assert_eq!(b.xoay(nx, &[0, 7], &[], 90, false), 2);
    assert_eq!((b.trang[0].sua.goc, b.trang[7].sua.goc), (90, 180));
    // Gán I ẩn cờ, gỡ → hiện lại
    b.gan(TC, &[7], &[], Nhan::Index);
    assert_eq!(b.trang[7].nghi_xoay(), None);
    b.gan(TC, &[7], &[], Nhan::Index);
    assert_eq!(b.trang[7].nghi_xoay(), Some(90));
    // Xoay ở tab Văn bản = chốt luôn
    b.xoay(Nhom::VanBan, &[7], &[], 90, true);
    assert_eq!(b.trang[7].nghi_xoay(), None);
    assert_eq!(b.con_nghi(), (1, 0, 0));
    assert_eq!(b.tong, dem_lai(&b));
}

#[test]
fn xoay_cong_don_va_ve_0_khong_ghi_file() {
    let mut b = bang();
    b.xoay(TC, &[0, 2], &[], 90, false);
    b.xoay(TC, &[0], &[], 180, false);
    assert_eq!((b.trang[0].sua.goc, b.trang[2].sua.goc), (270, 90));
    b.xoay(TC, &[0], &[], 90, false);
    assert_eq!(b.trang[0].sua.goc, 0);
    let x = b.bang_xoay();
    assert_eq!(x["a.pdf"].len(), 1, "góc 0 chưa xác nhận không ghi");
    b.hoan_tac(TC).unwrap();
    assert_eq!(b.trang[0].sua.goc, 270);
}

#[test]
fn hoan_tac_rieng_tung_nhom() {
    let mut b = bang();
    let (nt, tr) = (Nhom::Loc(Loc::NghiTrang), Nhom::Loc(Loc::Trang));
    b.gan(TC, &[0], &[0], Nhan::Trang);
    b.duyet_nghi_trang(&[4], &[4], Nhan::Trang);
    // Ctrl+Z ở Nghi trắng chỉ trả a.5
    let kq = b.hoan_tac(nt).unwrap();
    assert_eq!((kq.mo_ta.as_str(), kq.so_trang, kq.bo_qua, kq.chon), ("gán Trắng 1 trang", 1, 0, vec![4]));
    assert!(b.trang[4].nghi_trang());
    assert_eq!(b.trang[0].nhan(), Nhan::Trang);
    assert!(b.hoan_tac(nt).is_none(), "nhóm rỗng");
    // Làm lại đúng nhóm
    b.lam_lai(nt).unwrap();
    assert_eq!(b.trang[4].nhan(), Nhan::Trang);
    // a.1 gán Trắng ở Tất cả rồi gán Index ở nhóm Trắng → Ctrl+Z ở Tất cả bỏ qua a.1
    b.gan(tr, &[0], &[], Nhan::Index);
    let kq = b.hoan_tac(TC).unwrap();
    assert_eq!((kq.so_trang, kq.bo_qua), (0, 1));
    assert_eq!(b.trang[0].nhan(), Nhan::Index);
    // Thao tác mới xoá ngăn làm lại của nhóm đó
    assert!(b.buoc_ke(TC, true).is_some());
    b.gan(TC, &[2], &[], Nhan::Split);
    assert!(b.buoc_ke(TC, true).is_none());
    // Tối đa 100 bước
    for _ in 0..120 {
        b.xoay(TC, &[3], &[], 90, false);
    }
    assert_eq!(b.lich_su[TC.chi_so()].hoan_tac.len(), BUOC_TOI_DA);
    assert_eq!(b.tong, dem_lai(&b));
}

#[test]
fn chuoi_thao_tac_ngau_nhien_dem_khop_va_hoan_tac_het_ve_ban_dau() {
    let mut hat = 0x9E3779B97F4A7C15u64;
    let mut ngau = move |n: u64| {
        hat ^= hat << 13;
        hat ^= hat >> 7;
        hat ^= hat << 17;
        hat % n
    };
    for _ in 0..200 {
        let mut b = bang();
        let ban_dau: Vec<Sua> = b.trang.iter().map(|t| t.sua).collect();
        let mut so_buoc = 0;
        for _ in 0..30 {
            let ds: Vec<u32> = (0..10).filter(|_| ngau(3) == 0).collect();
            let n = match ngau(9) {
                0 => b.gan(TC, &ds, &[], [Nhan::NoiDung, Nhan::Index, Nhan::Trang, Nhan::Split][ngau(4) as usize]),
                1 => b.xoa(TC, &ds, &[]),
                2 => b.khoi_phuc(TC, None, &[]),
                3 => b.xoay(TC, &ds, &[], [90, 180][ngau(2) as usize], ngau(2) == 0),
                4 => b.xoay_de_xuat(TC, &ds, &[]),
                5 => b.ve_chieu_goc(TC, &ds, &[]),
                6 => b.xac_nhan_xoay(TC, &ds, &[]),
                7 => {
                    // nhóm khác ghi vào lịch sử riêng → không tính vào bước của Tất cả, nhưng đổi trạng thái
                    let k = ngau(10) as u32;
                    b.dat_tu_dong(k, NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: ngau(2) == 0, nghi_xoay: None, nghi_tach: false });
                    0
                }
                _ => b.gan(TC, &ds, &[], Nhan::NoiDung),
            };
            so_buoc += (n > 0) as usize;
            assert_eq!(b.tong, dem_lai(&b));
        }
        for _ in 0..so_buoc {
            let kq = b.hoan_tac(TC).unwrap();
            assert_eq!(kq.bo_qua, 0);
        }
        assert!(b.hoan_tac(TC).is_none());
        assert_eq!(b.trang.iter().map(|t| t.sua).collect::<Vec<_>>(), ban_dau);
        assert_eq!(b.tong, dem_lai(&b));
    }
}

#[test]
fn mo_lai_thu_muc_khoi_phuc_sua_tay_xoay_va_co_duyet() {
    use crate::chung::pdf::cache_trang::TrangCache;
    use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
    use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;
    use crate::chuc_nang::tach_van_ban::core::phien::HoSoPhanTich;
    let kq = |v: f32| Some(KetQuaTrang { chi_so: Some(ChiSoTrang { dam: v, mau: 0.0 }), ..Default::default() });
    // 5 trang: Trắng, Nghi trắng, nội dung, nội dung, chưa phân tích
    let trang: Vec<TrangCache> = [kq(0.001), kq(0.02), kq(0.2), kq(0.2), None].into_iter().map(|ket_qua| TrangCache { ket_qua, ..Default::default() }).collect();
    let mut phien = PhienPhanTich { goc: "/x".into(), ho_so: vec![HoSoPhanTich { pdf: "/x/a.pdf".into(), tuong_doi: "a.pdf".into(), id: None, doi: false, trang, loi: None }], giu_nhan_trung: 0 };
    phien.ho_so[0].trang[3].trang_thai = CO_DA_XOA;
    let ch = CauHinhPhanTich { quet_ma: false, quet_xoay: false, ..Default::default() };
    // Không có file nhãn: toàn nhãn tự động
    let b = BangTrang::tu_phien(&phien, &ch, &Default::default(), &Default::default());
    assert_eq!(b.trang.iter().map(|t| t.nhan()).collect::<Vec<_>>(), [Nhan::Trang, Nhan::NoiDung, Nhan::NoiDung, Nhan::NoiDung, Nhan::NoiDung]);
    assert!(b.trang[1].nghi_trang() && b.trang[3].da_xoa());
    // File nhãn: trang 1 người bỏ Trắng, trang 3 gán Index, trang 5 (chưa phân tích) Split; trang 2 đã duyệt → Trắng
    let mut nf = BangNhan::new();
    nf.entry("a.pdf".into()).or_default().extend([(2, Nhan::Trang), (3, Nhan::Index), (5, Nhan::Split)]);
    let mut xf = BangXoay::new();
    xf.entry("a.pdf".into()).or_default().extend([(3, Xoay { goc: 90, xac_nhan: false }), (4, Xoay { goc: 0, xac_nhan: true })]);
    let mut b = BangTrang::tu_phien(&phien, &ch, &nf, &xf);
    assert_eq!(b.trang.iter().map(|t| t.sua.tay).collect::<Vec<_>>(), [Some(Nhan::NoiDung), Some(Nhan::Trang), Some(Nhan::Index), None, Some(Nhan::Split)]);
    assert_eq!(b.bang_nhan(), nf, "khứ hồi file nhãn");
    assert_eq!(b.bang_xoay(), xf, "khứ hồi file xoay");
    // Đổi ngưỡng: trang 1 (đã sửa tay) giữ nguyên
    b.gan_lai_tu_dong(&phien, &CauHinhPhanTich { nguong_trang: 0.0, nguong_nghi: 0.0, ..ch.clone() });
    assert_eq!(b.trang[0].nhan(), Nhan::NoiDung);
    assert_eq!(b.tong, dem_lai(&b));
    // Ghi cờ về phiên
    b.duyet_nghi_trang(&[], &[], Nhan::NoiDung);
    b.xoa(TC, &[0], &[]);
    b.chep_trang_thai(&mut phien);
    assert_eq!(phien.ho_so[0].trang.iter().map(|t| t.trang_thai).collect::<Vec<_>>(), [CO_DA_XOA, 0, 0, CO_DA_XOA, 0]);
}

#[test]
fn bang_nhan_ghi_nhan_dung() {
    let mut b = bang();
    b.gan(TC, &[6], &[], Nhan::Split);
    let n = b.bang_nhan();
    assert_eq!(n["a.pdf"].iter().map(|(&p, &n)| (p, n)).collect::<Vec<_>>(), [(2, Nhan::Index), (4, Nhan::Trang)]);
    assert_eq!(n["b/b.pdf"][&1], Nhan::Split);
    assert_eq!(b.trang[3].trang_thai_cache(), 0);
    assert_eq!((b.chi_so(1, 2), b.so_trang(0), b.so_trang(1)), (7, 6, 4));
    // a: Index ở trang 2, Trắng ở 4 → 2 văn bản [1] và [3..6] bỏ 4; b: Split trang 1 → 1 văn bản
    let a = b.van_ban(0);
    assert_eq!(a.van_ban.iter().map(|v| (v.tu, v.den, v.bo.clone())).collect::<Vec<_>>(), [(1, 1, vec![]), (3, 6, vec![4])]);
    assert_eq!(b.van_ban(1).van_ban.len(), 1);
}

/// Thứ tự hiện của hồ sơ `h` (chỉ số trang trong bảng), kể cả trang ẩn.
fn hien(b: &BangTrang, h: u32) -> Vec<u32> {
    b.thu_tu(Loc::TatCa, Some(h), Sap::ThuTu)
}

#[test]
fn doi_cho_hai_trang_xa_nhau_hoan_tac_lam_lai() {
    let mut b = bang();
    assert_eq!(hien(&b, 0), [0, 1, 2, 3, 4, 5]);
    assert_eq!(b.doi_cho(TC, 0, 4, &[0]), 2);
    assert_eq!(hien(&b, 0), [4, 1, 2, 3, 0, 5]);
    assert_eq!((b.vi_tri_trang(0), b.vi_tri_trang(4), b.da_doi_vi_tri(0), b.da_doi_vi_tri(1)), (5, 1, true, false));
    // Nhãn đi theo trang: trang gốc 2 vẫn Index, số trang gốc không đổi
    assert_eq!((b.trang[0].so, b.trang[1].nhan()), (1, Nhan::Index));
    assert_eq!(hien(&b, 1), [6, 7, 8, 9], "hồ sơ khác không đổi");
    assert_eq!(b.buoc_ke(TC, false), Some("Đổi chỗ 2 trang"));
    assert!(b.chua_luu && b.co_doi_thu_tu());
    assert_eq!(b.thu_tu_luu(0), [5, 2, 3, 4, 1, 6]);
    assert!(b.thu_tu_luu(1).is_empty(), "hồ sơ chưa đổi thứ tự: không lưu");
    // Không làm gì: trùng nhau, khác hồ sơ
    assert_eq!(b.doi_cho(TC, 4, 4, &[]), 0);
    assert_eq!(b.doi_cho(TC, 0, 7, &[]), 0);
    let r = b.hoan_tac(TC).unwrap();
    assert_eq!((r.mo_ta.as_str(), r.so_trang, r.bo_qua, r.chon.as_slice()), ("Đổi chỗ 2 trang", 2, 0, &[0][..]));
    assert_eq!(hien(&b, 0), [0, 1, 2, 3, 4, 5]);
    assert!(!b.co_doi_thu_tu());
    assert_eq!(b.lam_lai(TC).unwrap().so_trang, 2);
    assert_eq!(hien(&b, 0), [4, 1, 2, 3, 0, 5]);
}

#[test]
fn chen_nhom_truoc_sau_don_doan_giua() {
    let mut b = bang();
    // Trang gốc 5 chèn trước trang gốc 2: tr.2–4 dồn xuống
    assert_eq!(b.chen(TC, &[4], 1, false, &[4]), 1);
    assert_eq!(b.thu_tu_luu(0), [1, 5, 2, 3, 4, 6]);
    assert_eq!(b.buoc_ke(TC, false), Some("Di chuyển 1 trang"));
    // Nhóm {gốc 2, gốc 3} chèn sau trang gốc 6: đoạn giữa dồn lên, nhóm giữ thứ tự đang có
    assert_eq!(b.chen(TC, &[2, 1], 5, true, &[1, 2]), 2);
    assert_eq!(b.thu_tu_luu(0), [1, 5, 4, 6, 2, 3]);
    assert_eq!(b.buoc_ke(TC, false), Some("Di chuyển 2 trang"));
    // Chỗ chèn là chính trang trong nhóm, hoặc không đổi gì → không ghi bước
    let truoc = b.buoc_ke(TC, false).map(String::from);
    assert_eq!(b.chen(TC, &[1], 1, true, &[]), 0);
    // Thứ tự đang là 1, 5, 4, 6, 2, 3: gốc 4 chèn trước gốc 6 là vị trí hiện tại
    assert_eq!(b.chen(TC, &[3], 5, false, &[]), 0, "đã nằm ngay trước gốc 6");
    assert_eq!(b.buoc_ke(TC, false).map(String::from), truoc);
    // Trang của hồ sơ khác không đi theo
    assert_eq!(b.chen(TC, &[7], 0, false, &[]), 0, "nhóm toàn trang hồ sơ khác");
    b.hoan_tac(TC);
    b.hoan_tac(TC);
    assert!(!b.co_doi_thu_tu());
}

#[test]
fn dao_nguoc_rieng_tung_ho_so() {
    let mut b = bang();
    // a: trang gốc 2, 3, 4 · b: trang gốc 2, 3
    assert_eq!(b.dao_nguoc(TC, &[1, 2, 3, 7, 8], &[1, 2, 3, 7, 8]), 5);
    assert_eq!(b.thu_tu_luu(0), [1, 4, 3, 2, 5, 6]);
    assert_eq!(b.thu_tu_luu(1), [1, 3, 2, 4]);
    assert_eq!(b.buoc_ke(TC, false), Some("Đảo ngược 5 trang"));
    // Hồ sơ chỉ có 1 trang chọn thì bỏ qua
    assert_eq!(b.dao_nguoc(TC, &[0, 6, 7], &[]), 2);
    assert_eq!(b.thu_tu_luu(0), [1, 4, 3, 2, 5, 6]);
    assert_eq!(b.thu_tu_luu(1), [2, 3, 1, 4], "gốc 1 và 2 đổi chỗ cho nhau trong các vị trí của chúng");
    assert_eq!(b.dao_nguoc(TC, &[0], &[]), 0);
    // Hoàn tác từng bước, 1 bước = cả 2 hồ sơ
    assert_eq!(b.hoan_tac(TC).unwrap().so_trang, 2);
    assert_eq!(b.thu_tu_luu(1), [1, 3, 2, 4]);
    assert_eq!(b.hoan_tac(TC).unwrap().so_trang, 5);
    assert!(!b.co_doi_thu_tu());
}

#[test]
fn hoan_tac_bo_qua_khi_thu_tu_da_doi_o_nhom_khac() {
    let mut b = bang();
    b.doi_cho(TC, 0, 4, &[0]);
    b.doi_cho(Nhom::VanBan, 1, 2, &[]);
    let r = b.hoan_tac(TC).unwrap();
    assert_eq!((r.so_trang, r.bo_qua), (0, 2));
    assert_eq!(b.thu_tu_luu(0), [5, 3, 2, 4, 1, 6], "không đè thứ tự đã đổi ở nhóm khác");
}

#[test]
fn nhan_di_theo_trang_va_cat_van_ban_theo_thu_tu_moi() {
    let mut b = bang();
    let truoc = b.chu_ky_ho_so(false);
    // Tờ Index (trang gốc 2) dời lên đầu hồ sơ
    assert_eq!(b.chen(TC, &[1], 0, false, &[1]), 1);
    assert_eq!(b.thu_tu_luu(0), [2, 1, 3, 4, 5, 6]);
    let n = b.bang_nhan();
    assert_eq!(n["a.pdf"].iter().map(|(&p, &n)| (p, n)).collect::<Vec<_>>(), [(2, Nhan::Index), (4, Nhan::Trang)], "file nhãn vẫn theo trang gốc");
    let a = b.van_ban(0);
    assert_eq!(a.van_ban.len(), 1);
    assert!(!a.nguyen_ven);
    assert_eq!((a.van_ban[0].tu, a.van_ban[0].den, a.van_ban[0].bo.clone()), (2, 6, vec![4]));
    assert_eq!(a.van_ban[0].trang_giu.iter().map(|t| t.0).collect::<Vec<_>>(), [1, 3, 5, 6]);
    // Chữ ký đổi → lần lưu sau ghi hồ sơ này; hồ sơ kia giữ chữ ký
    let sau = b.chu_ky_ho_so(false);
    assert_ne!(sau["a.pdf"], truoc["a.pdf"]);
    assert_eq!(sau["b/b.pdf"], truoc["b/b.pdf"]);
    // Dời lại về chỗ cũ → chữ ký như lúc đầu
    b.hoan_tac(TC);
    assert_eq!(b.chu_ky_ho_so(false), truoc);
}

#[test]
fn nap_thu_tu_da_luu_chi_nhan_hoan_vi_du_trang() {
    let mut b = bang();
    assert!(!b.nap_thu_tu(0, &[2, 1]), "thiếu trang");
    assert!(!b.nap_thu_tu(0, &[1, 1, 3, 4, 5, 6]), "trùng trang");
    assert!(!b.nap_thu_tu(0, &[0, 2, 3, 4, 5, 6]), "trang 0");
    assert!(!b.nap_thu_tu(5, &[1]), "hồ sơ không có");
    assert!(!b.co_doi_thu_tu());
    assert!(b.nap_thu_tu(0, &[3, 1, 2, 6, 5, 4]));
    assert_eq!(hien(&b, 0), [2, 0, 1, 5, 4, 3]);
    assert_eq!(b.vi_tri_trang(2), 1);
    assert!(!b.chua_luu, "nạp lúc mở không phải sửa của người dùng");
    assert!(b.buoc_ke(TC, false).is_none());
    // Trang đã xoá khỏi lưới giữ nguyên chỗ trong thứ tự
    b.xoa(TC, &[0], &[]);
    assert_eq!(hien(&b, 0), [2, 1, 5, 4, 3]);
    assert_eq!(b.thu_tu_luu(0), [3, 1, 2, 6, 5, 4]);
}

fn lan_xoa(so: u32) -> LanXoa {
    use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, TapTrang};
    LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.1, 0.2, 0.2), trang: TapTrang::mot(so), chan: vec![], ai: false, nen_trang: false }
}

#[test]
fn xoa_ghim_them_bo_hoan_tac_lam_lai_theo_nhom_va_doi_chu_ky() {
    let mut b = bang();
    assert!(!b.co_xoa_ghim() && b.chu_ky_xoa_ghim(0) == 0);
    let pb0 = b.phien_ban;
    assert_eq!(b.them_xoa_ghim(TC, 0, lan_xoa(2), &[3]), 1);
    assert!(b.chua_luu && b.co_xoa_ghim());
    assert_eq!(b.phien_ban, pb0, "lần xoá không đổi nhãn / thứ tự → không buộc tính lại văn bản và thứ tự lưới");
    let ck1 = b.chu_ky_xoa_ghim(0);
    assert_ne!(ck1, 0);
    assert_eq!(b.chu_ky_xoa_ghim(1), 0, "hồ sơ khác không đổi");
    assert_eq!(b.them_xoa_ghim(TC, 0, lan_xoa(3), &[]), 1);
    assert_eq!(b.xoa_ghim(0).len(), 2);
    assert_ne!(b.chu_ky_xoa_ghim(0), ck1);
    // Một lần sửa nhiều hồ sơ = 1 bước
    assert_eq!(b.sua_xoa_ghim(TC, "xoá ghim hàng loạt", &[0, 1], &[], |d| d.push(lan_xoa(1))), 2);
    assert_eq!(b.buoc_ke(TC, false), Some("xoá ghim hàng loạt"));
    let kq = b.hoan_tac(TC).unwrap();
    assert_eq!((kq.so_trang, kq.bo_qua), (2, 0));
    assert_eq!((b.xoa_ghim(0).len(), b.xoa_ghim(1).len()), (2, 0));
    // Nhóm khác không đụng
    assert!(b.hoan_tac(Nhom::VanBan).is_none());
    // Làm lại trả đúng danh sách
    b.lam_lai(TC).unwrap();
    assert_eq!((b.xoa_ghim(0).len(), b.xoa_ghim(1).len()), (3, 1));
    // Hoàn tác hết → rỗng, chữ ký 0
    while b.hoan_tac(TC).is_some() {}
    assert!(!b.co_xoa_ghim() && b.chu_ky_xoa_ghim(0) == 0);
    // Bỏ lần xoá thứ i; i ngoài danh sách không ghi bước
    b.them_xoa_ghim(TC, 0, lan_xoa(2), &[]);
    b.them_xoa_ghim(TC, 0, lan_xoa(5), &[]);
    assert_eq!(b.bo_xoa_ghim(TC, 0, 9, &[]), 0);
    assert_eq!(b.bo_xoa_ghim(TC, 0, 0, &[]), 1);
    assert_eq!(b.xoa_ghim(0), [lan_xoa(5)]);
    b.hoan_tac(TC).unwrap();
    assert_eq!(b.xoa_ghim(0), [lan_xoa(2), lan_xoa(5)]);
}

#[test]
fn xoa_ghim_hoan_tac_bo_qua_khi_danh_sach_da_doi_o_nhom_khac() {
    let mut b = bang();
    b.them_xoa_ghim(TC, 0, lan_xoa(2), &[]);
    // Nhóm Index sửa tiếp cùng hồ sơ
    b.them_xoa_ghim(Nhom::Loc(Loc::Index), 0, lan_xoa(4), &[]);
    let kq = b.hoan_tac(TC).unwrap();
    assert_eq!((kq.so_trang, kq.bo_qua), (0, 1), "danh sách đã khác ảnh chụp sau → không ghi đè");
    assert_eq!(b.xoa_ghim(0).len(), 2);
}

#[test]
fn xoa_ghim_nap_khong_ghi_hoan_tac_khong_dat_chua_luu() {
    let mut b = bang();
    b.nap_xoa_ghim(1, vec![lan_xoa(1)]);
    assert!(!b.chua_luu && b.buoc_ke(TC, false).is_none());
    assert_eq!(b.xoa_ghim(1).len(), 1);
    b.nap_xoa_ghim(99, vec![lan_xoa(1)]); // hồ sơ không có → bỏ qua, không panic
}

// ---- Lát văn bản + Hiển thị ----

/// Bảng 1 hồ sơ `nhan.len()` trang với nhãn tự động theo từng vị trí.
fn bang_nhan_theo(nhan: &[Nhan]) -> BangTrang {
    let trang = nhan.iter().enumerate().map(|(i, &n)| TrangMeta { ho_so: 0, so: i as u32 + 1, dung_luong: 100 + i as u32, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: td(n, false, None), sua: Sua::default() }).collect();
    BangTrang::moi(vec!["a.pdf".into()], trang)
}

/// 10 trang: 1 Index · 2-4 nội dung · 5 Split · 6 nội dung · 7 Trắng · 8 nội dung · 9 Split · 10 nội dung
/// → ngoài văn bản [1], VB1 [2-4], VB2 [5-8, trắng bị bỏ], VB3 [9-10].
fn bang_lat() -> BangTrang {
    use Nhan::*;
    bang_nhan_theo(&[Index, NoiDung, NoiDung, NoiDung, Split, NoiDung, Trang, NoiDung, Split, NoiDung])
}

const KHONG_AN: HienThiTrang = HienThiTrang { an_trang: false, an_index: false, an_noi_dung: false };

fn khoi_gon(kh: &[KhoiVanBan]) -> Vec<(Option<usize>, usize, usize)> {
    kh.iter().map(|k| (k.so_vb, k.so_trang, k.so_o)).collect()
}

#[test]
fn hien_thi_an_tung_loai_va_to_hop() {
    let b = bang_lat();
    let tt = |an| b.thu_tu_hien(Loc::TatCa, None, Sap::ThuTu, an).0;
    assert_eq!(tt(KHONG_AN), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(tt(HienThiTrang { an_trang: true, ..KHONG_AN }), [0, 1, 2, 3, 4, 5, 7, 8, 9], "ẩn trắng (trang 7)");
    assert_eq!(tt(HienThiTrang { an_index: true, ..KHONG_AN }), [1, 2, 3, 4, 5, 6, 7, 8, 9], "ẩn index (trang 1)");
    assert_eq!(tt(HienThiTrang { an_noi_dung: true, ..KHONG_AN }), [0, 6], "ẩn nội dung gồm cả Split: còn Index + Trắng");
    assert_eq!(tt(HienThiTrang { an_trang: true, an_index: true, ..KHONG_AN }), [1, 2, 3, 4, 5, 7, 8, 9]);
    assert_eq!(tt(HienThiTrang { an_index: true, an_noi_dung: true, ..KHONG_AN }), [6]);
    assert_eq!(tt(HienThiTrang { an_trang: true, an_noi_dung: true, ..KHONG_AN }), [0]);
    assert!(tt(HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true }).is_empty(), "tick đủ 3 = ẩn hết");
}

#[test]
fn hien_thi_trang_split_bi_an_cung_noi_dung() {
    let h = HienThiTrang { an_noi_dung: true, ..KHONG_AN };
    assert!(h.an(Nhan::Split) && h.an(Nhan::NoiDung) && !h.an(Nhan::Index) && !h.an(Nhan::Trang));
    assert!(!KHONG_AN.co_an() && h.co_an());
}

#[test]
fn hien_thi_ap_cho_moi_bo_loc_va_chi_ho_so_dang_xem() {
    let b = bang();
    let an = HienThiTrang { an_trang: true, ..KHONG_AN };
    // Bộ lọc Trắng: toàn bộ trang Trắng bị ẩn → rỗng
    assert!(b.thu_tu_hien(Loc::Trang, None, Sap::ThuTu, an).0.is_empty());
    assert_eq!(b.thu_tu_hien(Loc::Trang, None, Sap::ThuTu, KHONG_AN).0, [3]);
    // Chỉ hồ sơ 1 (b): không có trang Trắng nên không đổi
    assert_eq!(b.thu_tu_hien(Loc::TatCa, Some(1), Sap::ThuTu, an).0, [6, 7, 8, 9]);
    // Sắp theo dung lượng vẫn bỏ trang ẩn
    assert!(!b.thu_tu_hien(Loc::TatCa, None, Sap::DungLuongTang, an).0.contains(&3));
}

#[test]
fn hien_thi_dem_va_chu_dem() {
    let b = bang_lat();
    let tat_ca = HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true };
    let so = SoLoai::cua(b.tong);
    assert_eq!(so, SoLoai { trang: 1, index: 1, noi_dung: 8 });
    assert_eq!(tat_ca.dem(b.tong), so);
    assert_eq!(tat_ca.chu_dem(b.tong), "Ẩn 1 trắng · 1 index · 8 nội dung");
    assert_eq!(HienThiTrang { an_noi_dung: true, ..KHONG_AN }.chu_dem(b.tong), "Ẩn 8 nội dung");
    assert_eq!(HienThiTrang { an_trang: true, an_index: true, ..KHONG_AN }.chu_dem(b.tong), "Ẩn 1 trắng · 1 index");
    assert_eq!(KHONG_AN.chu_dem(b.tong), "");
    // Số ẩn khớp số trang thực sự bị bỏ khỏi lưới
    let con = b.thu_tu_hien(Loc::TatCa, None, Sap::ThuTu, tat_ca).0.len() as u32;
    let a = tat_ca.dem(b.tong);
    assert_eq!(con + a.noi_dung + a.index + a.trang, b.tong.hien);
}

#[test]
fn hien_thi_trang_da_xoa_khong_tinh_vao_dem_an() {
    let mut b = bang_lat();
    b.sua(TC, "Xoá", &[2], &[], |t| Sua { co: t.sua.co | CO_DA_XOA, ..t.sua });
    let an = HienThiTrang { an_noi_dung: true, ..KHONG_AN };
    assert_eq!(an.dem(b.tong).noi_dung, 7, "trang đã xoá không nằm trong số đếm");
    assert_eq!(an.chu_dem(b.tong), "Ẩn 7 nội dung");
}

#[test]
fn lat_van_ban_chia_khoi_dung_va_nhan() {
    let b = bang_lat();
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, KHONG_AN);
    assert_eq!(ds, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], "Lát giữ thứ tự trang");
    // (số VB, số trang văn bản, số ô): ngoài [Index] · VB1 · VB2 (trắng là ô nhưng không tính vào 3 trang giữ) · VB3
    assert_eq!(khoi_gon(&khoi), [(None, 1, 1), (Some(1), 3, 3), (Some(2), 3, 4), (Some(3), 2, 2)]);
    assert_eq!(khoi.iter().map(|k| k.so_o).sum::<usize>(), ds.len());
    assert!(khoi.iter().all(|k| k.ho_so == 0));
}

#[test]
fn lat_van_ban_chi_o_bo_loc_tat_ca() {
    let b = bang_lat();
    for l in [Loc::Index, Loc::Trang, Loc::DiemCat, Loc::NghiTrang, Loc::NghiXoay] {
        let (ds, khoi) = b.thu_tu_hien(l, None, Sap::LatVanBan, KHONG_AN);
        assert!(khoi.is_empty(), "{l:?}: không chia khối");
        assert_eq!(ds, b.thu_tu(l, None, Sap::ThuTu));
    }
    assert!(b.thu_tu_hien(Loc::TatCa, None, Sap::ThuTu, KHONG_AN).1.is_empty());
    assert!(b.thu_tu_hien(Loc::TatCa, None, Sap::DungLuongTang, KHONG_AN).1.is_empty());
}

#[test]
fn lat_van_ban_voi_an_trang_bo_o_nhung_giu_so_trang_van_ban() {
    let b = bang_lat();
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, HienThiTrang { an_trang: true, ..KHONG_AN });
    assert_eq!(ds, [0, 1, 2, 3, 4, 5, 7, 8, 9]);
    assert_eq!(khoi_gon(&khoi), [(None, 1, 1), (Some(1), 3, 3), (Some(2), 3, 3), (Some(3), 2, 2)]);
    // Ẩn Index: khối "ngoài văn bản" không còn ô → bỏ khối
    let (_, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, HienThiTrang { an_index: true, ..KHONG_AN });
    assert_eq!(khoi_gon(&khoi), [(Some(1), 3, 3), (Some(2), 3, 4), (Some(3), 2, 2)]);
    // Ẩn nội dung: còn Index (ngoài) và Trắng (trong VB2)
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, HienThiTrang { an_noi_dung: true, ..KHONG_AN });
    assert_eq!(ds, [0, 6]);
    assert_eq!(khoi_gon(&khoi), [(None, 1, 1), (Some(2), 3, 1)]);
    // Ẩn hết: không ô, không khối
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true });
    assert!(ds.is_empty() && khoi.is_empty());
}

#[test]
fn lat_van_ban_nhieu_ho_so_khong_gop_khoi_qua_ho_so() {
    let b = bang();
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, KHONG_AN);
    assert_eq!(ds.len(), 10);
    assert_eq!(khoi.iter().map(|k| k.so_o).sum::<usize>(), 10);
    assert!(khoi.iter().any(|k| k.ho_so == 0) && khoi.iter().any(|k| k.ho_so == 1));
    // Mỗi khối chỉ chứa trang cùng hồ sơ, liên tiếp theo thứ tự khối
    let mut dau = 0;
    for k in &khoi {
        assert!(ds[dau..dau + k.so_o].iter().all(|&p| b.trang[p as usize].ho_so == k.ho_so));
        dau += k.so_o;
    }
    // Chỉ hồ sơ 1
    let (ds1, khoi1) = b.thu_tu_hien(Loc::TatCa, Some(1), Sap::LatVanBan, KHONG_AN);
    assert_eq!(ds1, [6, 7, 8, 9]);
    assert!(khoi1.iter().all(|k| k.ho_so == 1));
}

#[test]
fn lat_van_ban_theo_vi_tri_sau_khi_doi_cho() {
    let mut b = bang_lat();
    // Đổi chỗ trang 3 (nội dung VB1) và trang 9 (Split đầu VB3): nhãn đi theo trang, văn bản tính lại theo vị trí
    assert_eq!(b.doi_cho(TC, 2, 8, &[]), 2);
    let (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, KHONG_AN);
    assert_eq!(ds.len(), 10);
    assert_eq!(khoi.iter().map(|k| k.so_o).sum::<usize>(), 10);
    assert_eq!(ds, b.thu_tu(Loc::TatCa, None, Sap::ThuTu), "Lát vẫn là thứ tự vị trí hiện tại");
    assert_eq!(khoi.len(), b.van_ban(0).van_ban.len() + 1, "mỗi văn bản một khối + khối Index đầu hồ sơ");
}

#[test]
fn hien_thi_khong_doi_ket_qua_tach() {
    let b = bang_lat();
    let truoc = (b.van_ban(0), b.bang_nhan(), b.chu_ky_ho_so(false), b.tong, b.phien_ban);
    for an in [HienThiTrang { an_trang: true, ..KHONG_AN }, HienThiTrang { an_noi_dung: true, ..KHONG_AN }, HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true }] {
        for sap in [Sap::ThuTu, Sap::LatVanBan, Sap::DungLuongGiam] {
            let _ = b.thu_tu_hien(Loc::TatCa, None, sap, an);
        }
    }
    assert_eq!(truoc, (b.van_ban(0), b.bang_nhan(), b.chu_ky_ho_so(false), b.tong, b.phien_ban), "ẩn trang chỉ đổi danh sách hiện, không đổi nhãn / văn bản / số đếm");
    // Văn bản vẫn tính cả trang đang ẩn
    assert_eq!(b.van_ban(0).van_ban.len(), 3);
}

#[test]
fn lat_van_ban_1000_trang_tinh_bo_cuc_nhanh() {
    use std::time::Instant;
    // 1000 trang, cứ ~7 trang một Split, rải Index / Trắng
    let nhan: Vec<Nhan> = (0..1000).map(|i| if i % 7 == 0 { Nhan::Split } else if i % 31 == 0 { Nhan::Index } else if i % 11 == 0 { Nhan::Trang } else { Nhan::NoiDung }).collect();
    let b = bang_nhan_theo(&nhan);
    let an = HienThiTrang { an_trang: true, an_index: true, ..KHONG_AN };
    // Làm nóng một lần rồi lấy lần nhanh nhất của 20 lần
    let _ = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, an);
    let mut tot_nhat = std::time::Duration::MAX;
    let (mut ds, mut khoi) = (Vec::new(), Vec::new());
    let mut bc = crate::giao_dien::bo_chon::BoCucLuoi::deu(1200.0, 120.0, 200.0, 12.0, 12.0, 16.0);
    for _ in 0..20 {
        let t = Instant::now();
        (ds, khoi) = b.thu_tu_hien(Loc::TatCa, None, Sap::LatVanBan, an);
        let so_o: Vec<usize> = khoi.iter().map(|k| k.so_o).collect();
        bc.dat_khoi(&so_o, 28.0);
        tot_nhat = tot_nhat.min(t.elapsed());
    }
    println!("1000 trang Lát + ẩn: {} ô, {} khối, bố cục {:?}", ds.len(), khoi.len(), tot_nhat);
    assert_eq!(khoi.iter().map(|k| k.so_o).sum::<usize>(), ds.len());
    // Chỉ vẽ hàng đang thấy: 1 màn 800 px không chạm quá vài chục ô
    let r = bc.o_trong(3000.0, 3800.0, ds.len());
    assert!(!r.is_empty() && r.len() < 80, "vẽ {} ô", r.len());
    assert!(tot_nhat.as_secs_f64() * 1e3 <= 5.0, "bố cục 1000 trang mất {tot_nhat:?} (> 5 ms)");
}

/// Đường thật của nút Tách: thao tác trên lưới (gán Trắng, gán Index, Xoá, xoay) → `ho_so_tach` → file ra.
#[test]
fn nut_tach_ap_trang_index_xoa_va_xoay_tu_luoi() {
    use crate::chung::pdf::cache_trang::TrangCache;
    use crate::chuc_nang::tach_van_ban::core::phien::HoSoPhanTich;
    use crate::chuc_nang::tach_van_ban::core::tach::{tach_thu_muc_voi, TuyChonTach, MAU_TEN_MAC_DINH};
    let goc = std::env::temp_dir().join(format!("dema4_nut_tach_luoi_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    let nguon = goc.join("nguon");
    std::fs::create_dir_all(&nguon).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 7);
    let trang: Vec<TrangCache> = (0..7).map(|_| TrangCache::default()).collect();
    let phien = PhienPhanTich { goc: nguon.clone(), ho_so: vec![HoSoPhanTich { pdf: nguon.join("a.pdf"), tuong_doi: "a.pdf".into(), id: None, doi: false, trang, loi: None }], giu_nhan_trung: 0 };
    let mut b = BangTrang::tu_phien(&phien, &CauHinhPhanTich::default(), &Default::default(), &Default::default());
    // Trắng trang 2, Index trang 4, Xoá trang 6, xoay trang 7 → văn bản [1, 3] và [5, 7↻90]
    b.gan(TC, &[1], &[], Nhan::Trang);
    b.gan(TC, &[3], &[], Nhan::Index);
    b.xoa(TC, &[5], &[]);
    b.xoay(TC, &[6], &[], 90, false);
    let hs = crate::chuc_nang::tach_van_ban::gui::nut_tach::ho_so_tach(&phien, &b);
    let kq = tach_thu_muc_voi(&nguon, &goc.join("ra"), &hs, MAU_TEN_MAC_DINH, &std::sync::atomic::AtomicBool::new(false), &|_| {}, &TuyChonTach::default()).unwrap();
    let chu = |p: &std::path::Path| {
        let d = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        (0..d.page_count().unwrap()).map(|i| d.load_page(i).unwrap().text(Default::default()).unwrap().trim().to_string()).collect::<Vec<_>>()
    };
    let ra: Vec<Vec<String>> = kq.dong.iter().map(|d| chu(&d.file_ra)).collect();
    assert_eq!(ra, vec![vec!["Trang 1", "Trang 3"], vec!["Trang 5", "Trang 7"]]);
    let doc = mupdf::pdf::PdfDocument::open(kq.dong[1].file_ra.to_str().unwrap()).unwrap();
    assert_eq!(doc.find_page(1).unwrap().get_dict("Rotate").unwrap().unwrap().as_int().unwrap(), 90, "trang 7 xoay 90");
    // Tab Văn bản / số đếm dùng cùng dải: văn bản 2 bỏ trang 6 đã xoá
    assert_eq!(b.van_ban(0).van_ban[1].trang_giu.iter().map(|t| t.0).collect::<Vec<_>>(), [5, 7]);
    let _ = std::fs::remove_dir_all(&goc);
}
