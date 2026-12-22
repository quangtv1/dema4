//! Tách thật ra đĩa theo từng Kiểu lưu: file tạo ra phải khớp đúng kế hoạch xem trước (popup Vị trí lưu), file gốc
//! không bị đụng trừ khi chọn ghi đè.

use super::dau_ra::{self, DauRa, GhiRa, HoSoXem, TrangThai};
use super::nhan::{tinh_dai, Nhan, Xoay};
use super::tach::{tach_thu_muc_voi, HoSoTach, TuyChonTach};
use crate::chung::thu_nghiem::tao_pdf;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const MAU: &str = "{hoso}.{n}";

/// Lô mẫu trong `d/nguon`:
/// - `HOP 1/a.pdf` 4 trang, Split ở trang 3 → 2 văn bản
/// - `HOP 1/b.pdf` 2 trang, không nhãn → chép nguyên (1 văn bản)
/// - `HOP 2/c.pdf` 3 trang, xoay trang 1 → 1 văn bản nhưng phải ghi lại
struct Lo {
    d: PathBuf,
    nguon: PathBuf,
    ra: PathBuf,
    ho_so: Vec<HoSoTach>,
}

impl Lo {
    fn moi(ten: &str) -> Lo {
        let d = std::env::temp_dir().join(format!("dema4_dau_ra_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("nguon");
        for (p, n) in [("HOP 1/a.pdf", 4), ("HOP 1/b.pdf", 2), ("HOP 2/c.pdf", 3)] {
            let f = nguon.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            tao_pdf(&f, n);
        }
        let hs = |p: &str, nhan: &[(usize, Nhan)], xoay: &[(usize, u16)]| HoSoTach {
            pdf: nguon.join(p),
            nhan: nhan.iter().copied().collect(),
            xoay: xoay.iter().map(|&(t, goc)| (t, Xoay { goc, xac_nhan: true })).collect(),
            thu_tu: Vec::new(),
            id: None,
        };
        let ho_so = vec![hs("HOP 1/a.pdf", &[(3, Nhan::Split)], &[]), hs("HOP 1/b.pdf", &[], &[]), hs("HOP 2/c.pdf", &[], &[(1, 90)])];
        Lo { ra: d.join("nguon_vanban"), d, nguon, ho_so }
    }

    /// Hồ sơ dạng xem trước (số văn bản, chép nguyên) — như màn Tách đưa cho popup.
    fn xem(&self) -> Vec<HoSoXem> {
        let so_trang = [4, 2, 3];
        self.ho_so
            .iter()
            .zip(so_trang)
            .map(|(h, n)| {
                let dai = tinh_dai(n, &h.nhan, &h.xoay);
                HoSoXem { pdf: h.pdf.clone(), so_van_ban: dai.van_ban.len(), nguyen_ven: dai.nguyen_ven }
            })
            .collect()
    }

    fn tach(&self, dr: DauRa, ghi_de_goc: bool) -> super::tach::KetQuaTach {
        let tuy = TuyChonTach { dau_ra: dr, ghi_de_goc, ..Default::default() };
        tach_thu_muc_voi(&self.nguon, &self.ra, &self.ho_so, MAU, &AtomicBool::new(false), &|_| {}, &tuy).unwrap()
    }

    /// Mọi file PDF dưới `d` (đường dẫn tương đối, dùng `/`).
    fn pdf(&self) -> BTreeSet<String> {
        fn quet(goc: &Path, d: &Path, ra: &mut BTreeSet<String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    quet(goc, &p, ra);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
                    ra.insert(p.strip_prefix(goc).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut ra = BTreeSet::new();
        quet(&self.d, &self.d, &mut ra);
        ra
    }

    fn tuong_doi(&self, p: &Path) -> String {
        p.strip_prefix(&self.d).unwrap().to_string_lossy().replace('\\', "/")
    }
}

impl Drop for Lo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&self.nguon));
        let _ = std::fs::remove_dir_all(&self.d);
    }
}

fn tap(ds: &[&str]) -> BTreeSet<String> {
    ds.iter().map(|s| s.to_string()).collect()
}

const GOC: [&str; 3] = ["nguon/HOP 1/a.pdf", "nguon/HOP 1/b.pdf", "nguon/HOP 2/c.pdf"];

/// Tách theo `dr` rồi kiểm: không lỗi, file trên đĩa = gốc + `moi`, và đúng bằng các file kế hoạch hứa tạo.
fn kiem_kieu(ten: &str, dr: DauRa, moi: &[&str]) {
    let lo = Lo::moi(ten);
    let goc_truoc: Vec<Vec<u8>> = lo.ho_so.iter().map(|h| std::fs::read(&h.pdf).unwrap()).collect();
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &lo.xem(), MAU, &dr);
    assert!(!kh.co_loi() && kh.so_se_hoi == 0, "{ten}: kế hoạch không lỗi");
    let kq = lo.tach(dr, false);
    assert!(kq.loi.is_empty(), "{ten}: {:?}", kq.loi);
    let mut mong = tap(&GOC);
    mong.extend(moi.iter().map(|s| s.to_string()));
    assert_eq!(lo.pdf(), mong, "{ten}: file trên đĩa");
    let ke_hoach: BTreeSet<String> = kh.file.iter().filter(|f| f.trang_thai == TrangThai::TaoMoi).map(|f| lo.tuong_doi(&f.duong_dan)).collect();
    assert_eq!(ke_hoach, tap(moi), "{ten}: xem trước khớp kết quả thật");
    for (h, truoc) in lo.ho_so.iter().zip(goc_truoc) {
        assert_eq!(std::fs::read(&h.pdf).unwrap(), truoc, "{ten}: file gốc giữ nguyên");
    }
}

fn dr(ghi_ra: GhiRa) -> DauRa {
    DauRa { ghi_ra, ..Default::default() }
}

#[test]
fn theo_ho_so_moi_ho_so_mot_thu_muc_trong_dich() {
    kiem_kieu("ho_so", dr(GhiRa::TheoHoSo), &["nguon_vanban/HOP 1/a/a.1.pdf", "nguon_vanban/HOP 1/a/a.2.pdf", "nguon_vanban/HOP 1/b/b.1.pdf", "nguon_vanban/HOP 2/c/c.1.pdf"]);
}

#[test]
fn theo_hop_giu_cay_khong_tao_thu_muc_ho_so() {
    kiem_kieu("hop", dr(GhiRa::TheoHop), &["nguon_vanban/HOP 1/a.1.pdf", "nguon_vanban/HOP 1/a.2.pdf", "nguon_vanban/HOP 1/b.1.pdf", "nguon_vanban/HOP 2/c.1.pdf"]);
}

#[test]
fn don_chung_tat_ca_vao_mot_thu_muc() {
    kiem_kieu("don", dr(GhiRa::DonChung), &["nguon_vanban/a.1.pdf", "nguon_vanban/a.2.pdf", "nguon_vanban/b.1.pdf", "nguon_vanban/c.1.pdf"]);
}

#[test]
fn canh_goc_ghi_ngay_canh_file_goc() {
    kiem_kieu("canh", dr(GhiRa::CanhGoc), &["nguon/HOP 1/a.1.pdf", "nguon/HOP 1/a.2.pdf", "nguon/HOP 1/b.1.pdf", "nguon/HOP 2/c.1.pdf"]);
}

#[test]
fn canh_goc_thu_muc_moi_ho_so_mot_thu_muc_con_canh_file() {
    kiem_kieu("canh_tm", dr(GhiRa::CanhGocThuMuc), &["nguon/HOP 1/a/a.1.pdf", "nguon/HOP 1/a/a.2.pdf", "nguon/HOP 1/b/b.1.pdf", "nguon/HOP 2/c/c.1.pdf"]);
}

#[test]
fn so_bat_dau_doi_so_dau_tien_cua_moi_ho_so() {
    kiem_kieu("bat_dau", DauRa { ghi_ra: GhiRa::TheoHop, so_bat_dau: 0, giu_ten: false }, &["nguon_vanban/HOP 1/a.0.pdf", "nguon_vanban/HOP 1/a.1.pdf", "nguon_vanban/HOP 1/b.0.pdf", "nguon_vanban/HOP 2/c.0.pdf"]);
}

#[test]
fn giu_ten_goc_vao_thu_muc_dich_chi_ap_ho_so_mot_van_ban() {
    kiem_kieu("giu_ten", DauRa { ghi_ra: GhiRa::TheoHop, so_bat_dau: 1, giu_ten: true }, &["nguon_vanban/HOP 1/a.1.pdf", "nguon_vanban/HOP 1/a.2.pdf", "nguon_vanban/HOP 1/b.pdf", "nguon_vanban/HOP 2/c.pdf"]);
}

#[test]
fn ghi_de_ho_so_chep_nguyen_giu_nguyen_ho_so_sua_thi_thay_file_goc() {
    let lo = Lo::moi("ghi_de");
    let d = DauRa { ghi_ra: GhiRa::GhiDe, so_bat_dau: 1, giu_ten: true };
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &lo.xem(), MAU, &d);
    let tt: BTreeMap<String, TrangThai> = kh.file.iter().map(|f| (lo.tuong_doi(&f.duong_dan), f.trang_thai)).collect();
    assert_eq!(tt.get("nguon/HOP 1/b.pdf"), Some(&TrangThai::GiuNguyen));
    assert_eq!(tt.get("nguon/HOP 2/c.pdf"), Some(&TrangThai::GhiDeGoc));
    assert_eq!(tt.get("nguon/HOP 1/a.1.pdf"), Some(&TrangThai::TaoMoi));
    assert!(!kh.co_loi() && kh.so_se_hoi == 0, "Ghi đè đã chọn: không hỏi lại");
    let (b, c) = (std::fs::read(&lo.ho_so[1].pdf).unwrap(), std::fs::read(&lo.ho_so[2].pdf).unwrap());
    let kq = lo.tach(d, false);
    assert!(kq.loi.is_empty(), "{:?}", kq.loi);
    assert_eq!(lo.pdf(), tap(&[GOC[0], GOC[1], GOC[2], "nguon/HOP 1/a.1.pdf", "nguon/HOP 1/a.2.pdf"]));
    assert_eq!(std::fs::read(&lo.ho_so[1].pdf).unwrap(), b, "chép nguyên: không ghi lại file gốc");
    assert_ne!(std::fs::read(&lo.ho_so[2].pdf).unwrap(), c, "hồ sơ có xoay: file gốc được thay bằng bản đã tách");
    assert!(std::fs::read(&lo.ho_so[0].pdf).is_ok(), "hồ sơ nhiều văn bản: file gốc còn nguyên");
}

#[test]
fn canh_goc_giu_ten_trung_file_goc_thi_hoi_va_tu_choi_khi_chua_dong_y() {
    let lo = Lo::moi("se_hoi");
    let d = DauRa { ghi_ra: GhiRa::CanhGoc, so_bat_dau: 1, giu_ten: true };
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &lo.xem(), MAU, &d);
    assert_eq!(kh.so_se_hoi, 1, "chỉ c.pdf (có xoay) mới phải ghi đè gốc; b.pdf chép nguyên thì giữ");
    let c = std::fs::read(&lo.ho_so[2].pdf).unwrap();
    let kq = lo.tach(d, false);
    assert_eq!(kq.loi.len(), 1, "{:?}", kq.loi);
    assert!(kq.loi[0].0 == lo.ho_so[2].pdf && kq.loi[0].1.contains("trùng đúng file gốc"), "{:?}", kq.loi);
    assert_eq!(std::fs::read(&lo.ho_so[2].pdf).unwrap(), c, "chưa đồng ý: không đụng file gốc");
    // Người dùng bấm "Ghi đè file gốc" ở hộp hỏi
    let kq = lo.tach(d, true);
    assert!(kq.loi.is_empty(), "{:?}", kq.loi);
    assert_ne!(std::fs::read(&lo.ho_so[2].pdf).unwrap(), c);
}

#[test]
fn don_chung_trung_ten_bao_truoc_va_mau_kem_hop_het_trung() {
    let lo = Lo::moi("trung");
    // Thêm hồ sơ cùng tên a.pdf ở hộp khác
    let a2 = lo.nguon.join("HOP 2/a.pdf");
    tao_pdf(&a2, 2);
    let mut xem = lo.xem();
    xem.push(HoSoXem { pdf: a2, so_van_ban: 1, nguyen_ven: true });
    let d = dr(GhiRa::DonChung);
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &xem, MAU, &d);
    assert!(kh.so_trung > 0 && kh.ten_trung.as_deref() == Some("a"), "{:?}", (kh.so_trung, &kh.ten_trung));
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &xem, "{thumuc}_{hoso}.{n}", &d);
    assert_eq!(kh.so_trung, 0, "mẫu kèm tên hộp gỡ trùng");
}

#[test]
fn dich_nam_trong_nguon_va_mau_thieu_n_la_loi_ke_hoach() {
    let lo = Lo::moi("loi");
    let ra = dau_ra::thu_muc_dich(&lo.nguon, "", &lo.nguon.join("HOP 1").display().to_string(), GhiRa::TheoHoSo);
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, ra.as_deref().map_err(|e| e.as_str()), &lo.xem(), MAU, &dr(GhiRa::TheoHoSo));
    assert!(kh.loi_dich.as_deref().is_some_and(|e| e.contains("nằm trong thư mục nguồn")), "{:?}", kh.loi_dich);
    let kh = dau_ra::lap_ke_hoach(&lo.nguon, Ok(&lo.ra), &lo.xem(), "{hoso}", &dr(GhiRa::TheoHoSo));
    assert!(kh.thieu_n);
    // Kiểu cạnh gốc bỏ qua ô Đích (kể cả Đích đang sai)
    let ra = dau_ra::thu_muc_dich(&lo.nguon, "", &lo.nguon.join("HOP 1").display().to_string(), GhiRa::CanhGocThuMuc);
    assert!(ra.is_ok(), "{ra:?}");
}

#[test]
fn tach_lai_kieu_thu_muc_rieng_xoa_ban_cu_nhung_khong_dong_file_khac() {
    let lo = Lo::moi("tach_lai");
    let d = dr(GhiRa::CanhGocThuMuc);
    lo.tach(d, false);
    // Lần sau a chỉ còn 1 văn bản: a.2 cũ phải bị dọn, file lạ người dùng để trong thư mục giữ nguyên
    let la = lo.nguon.join("HOP 1/a/ghi_chu.pdf");
    tao_pdf(&la, 1);
    let mut lo2 = Lo { d: lo.d.clone(), nguon: lo.nguon.clone(), ra: lo.ra.clone(), ho_so: Vec::new() };
    lo2.ho_so = vec![HoSoTach { pdf: lo.nguon.join("HOP 1/a.pdf"), nhan: BTreeMap::new(), xoay: [(1, Xoay { goc: 90, xac_nhan: true })].into(), thu_tu: Vec::new(), id: None }];
    let kq = lo2.tach(d, false);
    assert!(kq.loi.is_empty(), "{:?}", kq.loi);
    let co = lo.pdf();
    assert!(co.contains("nguon/HOP 1/a/a.1.pdf") && !co.contains("nguon/HOP 1/a/a.2.pdf"), "{co:?}");
    assert!(co.contains("nguon/HOP 1/a/ghi_chu.pdf") && co.contains("nguon/HOP 1/a.pdf"), "{co:?}");
    std::mem::forget(lo2);
}

/// Hồ sơ màn Tách thấy khi mở lại thư mục nguồn (đường quét thật của Phân tích / Cập nhật).
fn ho_so_mo_lai(lo: &Lo) -> Vec<String> {
    let p = super::phien::PhienPhanTich::mo(&lo.nguon, &AtomicBool::new(false));
    let mut ds: Vec<String> = p.ho_so.iter().map(|h| lo.tuong_doi(&h.pdf)).collect();
    ds.sort();
    ds
}

#[test]
fn mo_lai_sau_khi_tach_canh_goc_khong_coi_van_ban_la_ho_so() {
    for g in [GhiRa::CanhGoc, GhiRa::CanhGocThuMuc, GhiRa::GhiDe, GhiRa::TheoHoSo] {
        let lo = Lo::moi(&format!("mo_lai_{}", g.khoa()));
        let kq = lo.tach(DauRa { ghi_ra: g, so_bat_dau: 1, giu_ten: g == GhiRa::GhiDe }, false);
        assert!(kq.loi.is_empty() && kq.canh_bao.is_empty(), "{g:?}: {:?} {:?}", kq.loi, kq.canh_bao);
        assert!(lo.pdf().len() > 3 || g == GhiRa::TheoHoSo, "{g:?}: đã ghi văn bản cạnh gốc");
        assert_eq!(ho_so_mo_lai(&lo), GOC.to_vec(), "{g:?}: mở lại chỉ thấy 3 hồ sơ gốc");
        // Tách lần 2 trên đúng danh sách quét được: không tách chồng văn bản của lần 1
        let truoc = lo.pdf();
        let kq = lo.tach(DauRa { ghi_ra: g, so_bat_dau: 1, giu_ten: g == GhiRa::GhiDe }, false);
        assert!(kq.loi.is_empty(), "{g:?}: {:?}", kq.loi);
        assert_eq!(lo.pdf(), truoc, "{g:?}: tách lại ra đúng bộ file cũ");
        assert_eq!(ho_so_mo_lai(&lo), GOC.to_vec(), "{g:?}: sau lần 2");
    }
}

#[test]
fn tach_lai_it_van_ban_hon_xoa_dung_van_ban_cu_o_thu_muc_dung_chung() {
    for g in [GhiRa::CanhGoc, GhiRa::TheoHop, GhiRa::DonChung] {
        let lo = Lo::moi(&format!("it_hon_{}", g.khoa()));
        lo.tach(dr(g), false);
        let thu = if g.canh_goc() { "nguon/HOP 1/" } else if g == GhiRa::TheoHop { "nguon_vanban/HOP 1/" } else { "nguon_vanban/" };
        assert!(lo.pdf().contains(&format!("{thu}a.2.pdf")));
        // Lần 2 chỉ tách lại a, giờ 1 văn bản (bỏ Split, xoay trang 1)
        let a = Lo { d: lo.d.clone(), nguon: lo.nguon.clone(), ra: lo.ra.clone(), ho_so: vec![HoSoTach { pdf: lo.ho_so[0].pdf.clone(), nhan: BTreeMap::new(), xoay: [(1, Xoay { goc: 90, xac_nhan: true })].into(), thu_tu: Vec::new(), id: None }] };
        let kq = a.tach(dr(g), false);
        assert!(kq.loi.is_empty() && kq.khong_xoa.is_empty(), "{g:?}: {:?} {:?}", kq.loi, kq.khong_xoa);
        let co = lo.pdf();
        assert!(co.contains(&format!("{thu}a.1.pdf")) && !co.contains(&format!("{thu}a.2.pdf")), "{g:?}: a.2 cũ bị dọn: {co:?}");
        let c1 = if g == GhiRa::DonChung { format!("{thu}c.1.pdf") } else { format!("{}c.1.pdf", thu.replace("HOP 1", "HOP 2")) };
        assert!(co.contains(&format!("{thu}b.1.pdf")) && co.contains(&c1), "{g:?}: văn bản hồ sơ khác giữ nguyên: {co:?}");
        assert!(GOC.iter().all(|f| co.contains(*f)), "{g:?}: file gốc còn đủ");
        if g.canh_goc() {
            assert_eq!(ho_so_mo_lai(&lo), GOC.to_vec(), "{g:?}: b, c vẫn được nhớ là văn bản");
        }
        std::mem::forget(a);
    }
}

#[test]
fn ho_so_goc_bi_xoa_thi_van_ban_hien_lai_khi_quet() {
    let lo = Lo::moi("goc_mat");
    lo.tach(dr(GhiRa::CanhGoc), false);
    std::fs::remove_file(&lo.ho_so[1].pdf).unwrap();
    let ds = ho_so_mo_lai(&lo);
    assert!(ds.contains(&"nguon/HOP 1/b.1.pdf".to_string()), "không giấu văn bản mồ côi: {ds:?}");
    assert!(!ds.contains(&"nguon/HOP 1/a.1.pdf".to_string()), "{ds:?}");
}

#[test]
fn tach_ra_dich_khac_khong_xoa_ban_o_dich_cu() {
    let lo = Lo::moi("dich_khac");
    lo.tach(dr(GhiRa::TheoHop), false);
    let mut lo2 = Lo { d: lo.d.clone(), nguon: lo.nguon.clone(), ra: lo.d.join("dich_moi"), ho_so: Vec::new() };
    lo2.ho_so = lo.ho_so.iter().map(|h| HoSoTach { pdf: h.pdf.clone(), nhan: h.nhan.clone(), xoay: h.xoay.clone(), thu_tu: h.thu_tu.clone(), id: h.id }).collect();
    let kq = lo2.tach(dr(GhiRa::TheoHop), false);
    assert!(kq.loi.is_empty() && kq.khong_xoa.is_empty(), "{:?} {:?}", kq.loi, kq.khong_xoa);
    let co = lo.pdf();
    for f in ["nguon_vanban/HOP 1/a.1.pdf", "nguon_vanban/HOP 1/a.2.pdf", "dich_moi/HOP 1/a.1.pdf", "dich_moi/HOP 1/a.2.pdf"] {
        assert!(co.contains(f), "{f}: {co:?}");
    }
    // Đổi Kiểu lưu sang cạnh gốc: bản trong thư mục đích cũ cũng giữ
    let kq = lo2.tach(dr(GhiRa::CanhGoc), false);
    assert!(kq.loi.is_empty(), "{:?}", kq.loi);
    assert!(lo.pdf().contains("dich_moi/HOP 1/a.2.pdf") && lo.pdf().contains("nguon/HOP 1/a.2.pdf"));
    assert_eq!(ho_so_mo_lai(&lo), GOC.to_vec());
    std::mem::forget(lo2);
}
