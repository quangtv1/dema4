//! Test vùng xem trang: tìm chữ mốc, vị trí có sẵn, khung gửi cho lô, vị trí khung sau khi ký.

use std::path::Path;

use super::khung::HinhChuNhat;
use super::trang::{tim_chu, ViTriChu};
use super::{dat_duoi_chu, ApCho, ChonTrang, DauVao, ViTri, ViTriChon};
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, PagePick, SignatureMode};
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;

/// Một trang của PDF thử.
pub(crate) struct TrangThu {
    pub rong: f64,
    pub cao: f64,
    pub xoay: i32,
    /// Các dòng chữ (ASCII) đặt ở `(x, y)` tính từ góc dưới trái của trang chưa xoay.
    pub chu: Vec<(&'static str, f64, f64)>,
}

impl TrangThu {
    pub(crate) fn a4() -> Self {
        Self { rong: 595.0, cao: 842.0, xoay: 0, chu: Vec::new() }
    }
}

/// PDF thử nhiều trang với xref đúng (đủ cho cả MuPDF và bộ đọc nối bản của Ký số).
pub(crate) fn pdf_thu(trang: &[TrangThu]) -> Vec<u8> {
    let mut vat: Vec<String> = Vec::new();
    let so_trang = trang.len();
    let kids: Vec<String> = (0..so_trang).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    vat.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    vat.push(format!("<< /Type /Pages /Kids [{}] /Count {so_trang} >>", kids.join(" ")));
    vat.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for (i, t) in trang.iter().enumerate() {
        vat.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Rotate {} /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", t.rong, t.cao, t.xoay, 5 + 2 * i));
        let nd: String = t.chu.iter().map(|(c, x, y)| format!("BT /F1 14 Tf {x} {y} Td ({c}) Tj ET\n")).collect();
        vat.push(format!("<< /Length {} >>\nstream\n{nd}\nendstream", nd.len()));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut vi_tri = Vec::new();
    for (i, v) in vat.iter().enumerate() {
        vi_tri.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{v}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", vat.len() + 1).as_bytes());
    for v in vi_tri {
        out.extend_from_slice(format!("{v:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", vat.len() + 1).as_bytes());
    out
}

fn ghi(ten: &str, noi_dung: &[u8]) -> std::path::PathBuf {
    let d = super::super::tests::thu_muc(ten);
    let p = d.join("thu.pdf");
    std::fs::write(&p, noi_dung).unwrap();
    p
}

#[test]
fn tim_chu_lay_trang_cuoi_co_chu_va_hop_chu_tinh_tu_goc_tren_trai() {
    let mut t = vec![TrangThu::a4(), TrangThu::a4(), TrangThu::a4()];
    t[0].chu = vec![("CHU TICH", 100.0, 700.0)];
    t[2].chu = vec![("CHU TICH", 300.0, 100.0)];
    let p = ghi("tim_chu", &pdf_thu(&t));
    let c = tim_chu(&p, "chu tich").unwrap().expect("phải thấy chữ");
    assert_eq!(c.trang, 3, "lấy trang cuối có chữ");
    assert_eq!(c.kich, (595.0, 842.0));
    let (x0, y0, x1, y1) = c.hop;
    assert!((x0 - 300.0).abs() < 3.0 && x1 > x0 + 40.0, "x {x0}..{x1}");
    // chữ cao 14 pt đặt ở y = 100 từ đáy → khoảng 728–742 tính từ đỉnh
    assert!(y0 > 720.0 && y1 < 750.0 && y1 > y0, "y {y0}..{y1}");
    assert!(tim_chu(&p, "KHONG CO").unwrap().is_none());
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn khung_duoi_chu_nam_duoi_dong_chu_va_can_giua_theo_chu() {
    let cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let c = ViTriChu { trang: 2, kich: (595.0, 842.0), hop: (200.0, 400.0, 300.0, 414.0) };
    let p = dat_duoi_chu(&c, &cfg);
    assert_eq!(p.page, 2);
    assert!(p.y_ratio > 414.0 / 842.0, "khung phải ở dưới dòng chữ");
    assert!(p.y_ratio < 440.0 / 842.0, "và sát dòng chữ");
    assert!(((p.x_ratio + p.width_ratio / 2.0) * 595.0 - 250.0).abs() < 1.0, "tâm khung trùng tâm dòng chữ");
}

fn vao<'a>(cfg: &'a mut CauHinhKySo, ds: &'a [super::super::MucFile]) -> DauVao<'a> {
    DauVao { cfg, ds, xem: None, ho_ten: "NGUYỄN VĂN AN", khoa: false }
}

fn vt_3_trang() -> ViTri {
    let mut v = ViTri::default();
    v.kich = vec![(595.0, 842.0); 3];
    v
}

#[test]
fn goc_duoi_phai_cho_moi_file_sua_mau_con_rieng_file_chi_ghi_khung() {
    let mut cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let f = Path::new("a.pdf");
    let mut v = vt_3_trang();
    // Mọi file + trang cuối: sửa mẫu (đổi cấu hình), không tạo khung
    v.ap_cho = ApCho::MoiFile;
    assert!(v.ap_goc(&mut vao(&mut cfg, &[]), f, false));
    assert!(cfg.mau.iter().all(|m| m.anchor == crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor::Bl && m.page == PagePick::Last));
    assert!(v.chung.is_none() && v.rieng.is_empty());
    assert_eq!(v.vi_tri_chon, ViTriChon::GocTrai);
    // Riêng file + mọi trang: mỗi trang một khung, chỉ cho file này
    v.ap_cho = ApCho::RiengFile;
    v.trang_chon = ChonTrang::Moi;
    assert!(!v.ap_goc(&mut vao(&mut cfg, &[]), f, true));
    let k = &v.rieng[f];
    assert_eq!(k.iter().map(|p| p.page).collect::<Vec<_>>(), [1, 2, 3]);
    assert!(k.iter().all(|p| p.x_ratio > 0.5 && p.y_ratio > 0.85 && p.x_ratio + p.width_ratio <= 1.0 + 1e-9));
    assert!(v.chung.is_none());
}

#[test]
fn trang_so_k_cho_moi_file_ghi_khung_chung() {
    let mut cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let mut v = vt_3_trang();
    v.ap_cho = ApCho::MoiFile;
    v.trang_chon = ChonTrang::So(2);
    assert!(!v.ap_goc(&mut vao(&mut cfg, &[]), Path::new("a.pdf"), true));
    let c = v.chung.as_ref().expect("khung chung");
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].page, 2);
}

#[test]
fn khung_gui_cho_lo_la_khung_rieng_roi_khung_chung_roi_de_trong_de_theo_mau() {
    let mut v = vt_3_trang();
    let (a, b, c) = (Path::new("a.pdf").to_owned(), Path::new("b.pdf").to_owned(), Path::new("c.pdf").to_owned());
    let k = |x: f64| Placement { page: 3, x_ratio: x, y_ratio: 0.9, width_ratio: 0.2, height_ratio: 0.05 };
    v.rieng.insert(a.clone(), vec![k(0.1)]);
    let m = v.yeu_cau_cho(&[a.clone(), b.clone(), c.clone()]);
    assert_eq!(m.len(), 1, "file không có khung riêng và chưa có khung chung thì theo mẫu (không gửi)");
    assert_eq!(m[&a][0].x_ratio, 0.1);
    v.chung = Some(vec![k(0.5)]);
    let m = v.yeu_cau_cho(&[a.clone(), b.clone(), c]);
    assert_eq!(m[&a][0].x_ratio, 0.1, "khung riêng thắng khung chung");
    assert_eq!(m[&b][0].x_ratio, 0.5);
    assert_eq!(m.len(), 3);
}

#[test]
fn ve_vi_tri_mau_xoa_khung_theo_pham_vi() {
    let mut v = vt_3_trang();
    let (a, b) = (Path::new("a.pdf").to_owned(), Path::new("b.pdf").to_owned());
    let k = Placement { page: 1, x_ratio: 0.1, y_ratio: 0.1, width_ratio: 0.2, height_ratio: 0.05 };
    v.rieng.insert(a.clone(), vec![k]);
    v.rieng.insert(b.clone(), vec![k]);
    v.chung = Some(vec![k]);
    v.ap_cho = ApCho::RiengFile;
    v.ve_mau(&a);
    assert!(!v.rieng.contains_key(&a) && v.rieng.contains_key(&b) && v.chung.is_some());
    v.ap_cho = ApCho::MoiFile;
    v.ve_mau(&a);
    assert!(v.rieng.is_empty() && v.chung.is_none());
    assert_eq!(v.vi_tri_chon, ViTriChon::TheoMau);
}

#[test]
fn khung_hien_theo_mau_o_trang_cuoi_va_moi_trang_khi_ky_nhay() {
    let mut cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let v = vt_3_trang();
    let ds = v.khung_hien(&cfg, Path::new("a.pdf"));
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].page, 3);
    assert!(ds[0].x_ratio > 0.5 && ds[0].y_ratio > 0.8, "góc dưới phải: {:?}", ds[0]);
    cfg.kieu = crate::chuc_nang::ky_so::core::cau_hinh::SignKind::Initial;
    assert_eq!(v.khung_hien(&cfg, Path::new("a.pdf")).len(), 3, "ký nháy: mỗi trang một khung");
    cfg.hien_thi = SignatureMode::Hidden;
    assert!(v.khung_hien(&cfg, Path::new("a.pdf")).is_empty());
}

#[test]
fn doi_toa_do_man_va_ti_le_khong_lech_tren_trang_ngang() {
    // Trang ngang 842 × 595 hiện trong ô 400 × 283: khung 25 % × 10 % phải có cỡ đúng tỉ lệ trên màn
    let man = HinhChuNhat { x: 10.0, y: 20.0, rong: 400.0, cao: 283.0 };
    let r = super::khung::ti_le_sang_man(&Placement { page: 1, x_ratio: 0.5, y_ratio: 0.5, width_ratio: 0.25, height_ratio: 0.1 }, &man);
    assert!((r.rong - 100.0).abs() < 1e-9 && (r.cao - 28.3).abs() < 1e-9);
}

/// Đặt khung ở trang 2, ký thật, rồi đọc khung trong file đã ký: phải đúng chỗ (sai số ≤ 1 mm) trên trang dọc,
/// ngang và xoay.
#[test]
fn khung_dat_o_trang_2_goc_tren_trai_nam_dung_cho_trong_file_da_ky() {
    use crate::chuc_nang::ky_so::core::ky::sign_pdf;
    use crate::chuc_nang::ky_so::core::lo::bo_tri_file::dung_yeu_cau;
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
    use crate::chuc_nang::ky_so::core::pdf::quet_chu_ky::scan;

    let cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let pki = TestPki::new();
    let key = pki.software_key();
    let dung = Placement { page: 2, x_ratio: 0.08, y_ratio: 0.06, width_ratio: 0.3, height_ratio: 0.05 };
    for (ten, rong, cao, xoay) in [("doc", 595.0, 842.0, 0), ("ngang", 842.0, 595.0, 0), ("xoay90", 595.0, 842.0, 90), ("xoay270", 595.0, 842.0, 270)] {
        let mut t = vec![TrangThu::a4(), TrangThu::a4(), TrangThu::a4()];
        t[1] = TrangThu { rong, cao, xoay, chu: Vec::new() };
        let goc = pdf_thu(&t);
        let yc = dung_yeu_cau(&goc, "Nguyễn Văn Thử", &cfg, None, &[dung], 1_795_057_200, "30/11/2026 10:00").unwrap();
        assert_eq!(yc.widgets.len(), 1, "{ten}");
        let da_ky = sign_pdf(&goc, &yc, &key, std::slice::from_ref(&pki.ca), None).unwrap();
        let truong = scan(&da_ky.bytes).unwrap();
        let p = truong[0].placement.unwrap_or_else(|| panic!("{ten}: không đọc được khung"));
        assert_eq!(truong[0].page, Some(2), "{ten}");
        // Chiều hiển thị của trang (xoay 90 / 270 đổi rộng và cao)
        let (rong_hien, cao_hien) = if xoay % 180 == 90 { (cao, rong) } else { (rong, cao) };
        let mm = |ti_le: f64, canh: f64| (ti_le * canh / (72.0 / 25.4)).abs();
        assert!(mm(p.x_ratio - dung.x_ratio, rong_hien) <= 1.0, "{ten}: x lệch {p:?}");
        assert!(mm(p.y_ratio - dung.y_ratio, cao_hien) <= 1.0, "{ten}: y lệch {p:?}");
    }
}
