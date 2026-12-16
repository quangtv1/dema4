//! Test vùng xem trang: mô hình một dấu mỗi file (trang ký, dấu chung / riêng, hoàn tác), hình học dấu neo, và vị trí
//! dấu trong file sau khi ký.

use std::path::PathBuf;

use super::{doi_co, ep_hop, ApDung, BoDau, TrangKy, ViTri, ViTriDau, LE_GOC_MM};
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, SignatureMode};
use crate::chuc_nang::ky_so::core::lo::bo_tri_file::{dung_yeu_cau_neo, hop_neo, neo_tu_hop, DauNeo, TrangNeo};
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor;

const MM: f64 = 72.0 / 25.4;
const A4: (f64, f64) = (595.0, 842.0);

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

fn f(ten: &str) -> PathBuf {
    PathBuf::from(ten)
}

#[test]
fn mot_mau_cho_tat_ca_keo_o_file_nao_thi_moi_file_doi_theo_rieng_tung_file_thi_chi_file_do() {
    let mut b = BoDau::default();
    assert_eq!((b.vi_tri, b.ap_dung, b.trang_ky), (ViTriDau::TuDo, ApDung::Chung, TrangKy::Cuoi));
    // Mặc định: góc dưới phải, cách mép 14 mm, 86 × 30 mm
    assert_eq!(b.neo(&f("a")), DauNeo { goc: Anchor::Br, le_mm: (LE_GOC_MM, LE_GOC_MM), co_mm: crate::chuc_nang::ky_so::core::cau_hinh::DAU_CO_MAC_DINH_MM, trang: TrangNeo::Cuoi });
    b.dat_hop(&f("a"), A4, (10.0 * MM, 20.0 * MM, 60.0 * MM, 25.0 * MM));
    let (a, c) = (b.neo(&f("a")), b.neo(&f("b")));
    assert_eq!(a, c, "dấu chung: file khác cũng dời theo");
    assert_eq!(a.goc, Anchor::Tl);
    assert!((a.le_mm.0 - 10.0).abs() < 1e-6 && (a.le_mm.1 - 20.0).abs() < 1e-6 && (a.co_mm.0 - 60.0).abs() < 1e-6, "{a:?}");
    b.ap_dung = ApDung::Rieng;
    b.dat_hop(&f("a"), A4, (300.0, 700.0, 60.0 * MM, 25.0 * MM));
    assert_eq!(b.neo(&f("a")).goc, Anchor::Br);
    assert_eq!(b.neo(&f("b")), c, "dấu riêng không đổi file khác");
    // Chọn một góc có sẵn: mọi file về góc đó, bỏ dấu riêng, giữ cỡ
    b.dat_goc(Anchor::Bl);
    assert_eq!(b.neo(&f("a")), b.neo(&f("b")));
    assert_eq!((b.neo(&f("a")).goc, b.neo(&f("a")).le_mm, b.vi_tri), (Anchor::Bl, (LE_GOC_MM, LE_GOC_MM), ViTriDau::Goc(Anchor::Bl)));
    assert!((b.neo(&f("a")).co_mm.0 - 60.0).abs() < 1e-6);
    // Kéo khi đang ở góc có sẵn thì về Tự do
    b.dat_hop(&f("a"), A4, (100.0, 100.0, 100.0, 50.0));
    assert_eq!(b.vi_tri, ViTriDau::TuDo);
}

#[test]
fn dat_trang_chung_doi_trang_ky_cua_moi_file_rieng_thi_nho_theo_file() {
    let mut b = BoDau::default();
    assert_eq!(b.dat_trang(&f("a"), 3, 3), None, "trang cuối đã là trang ký: chỉ thêm dấu");
    assert!(b.co_dau.contains(&f("a")));
    assert!(b.dat_trang(&f("a"), 2, 3).unwrap().contains("trang 2"));
    assert_eq!((b.trang_ky, b.so_ky), (TrangKy::So, 2));
    assert_eq!(b.trang_neo(&f("b")), TrangNeo::So(2), "Tất cả danh sách file: file khác cùng trang");
    b.dat_trang(&f("a"), 1, 3);
    assert_eq!(b.trang_ky, TrangKy::Dau);
    b.ap_dung = ApDung::Rieng;
    b.dat_trang(&f("a"), 2, 3);
    assert_eq!(b.trang_ky, TrangKy::TuChon);
    assert_eq!(b.trang_neo(&f("a")).trong(3), 2);
    assert_eq!(b.trang_neo(&f("b")).trong(5), 5, "file khác vẫn theo trang chung (cuối)");
    // Trang số vượt số trang của file thì về trang cuối
    assert_eq!(TrangNeo::So(9).trong(4), 4);
}

#[test]
fn hoan_tac_tra_lai_dau_da_xoa_va_neo_cho_chi_gui_file_co_dau() {
    let mut v = ViTri::default();
    assert!(!v.hoan_tac());
    v.ghi_buoc();
    v.bo.co_dau.extend([f("a"), f("b")]);
    assert_eq!(v.neo_cho(&[f("a"), f("c")]).len(), 1, "file chưa có dấu không gửi cho lô");
    assert!(v.reset().contains("2 file"));
    assert!(v.bo.co_dau.is_empty());
    assert!(v.hoan_tac());
    assert_eq!(v.bo.co_dau.len(), 2);
    assert!(v.hoan_tac());
    assert!(v.bo.co_dau.is_empty());
    assert_eq!(v.reset(), "Chưa có dấu nào để xoá");
}

#[test]
fn hop_va_dau_neo_doi_qua_lai_khong_lech_va_giu_khoang_cach_mep_tren_kho_khac() {
    let a4_ngang = (842.0, 595.0);
    for hop in [(20.0, 30.0, 200.0, 80.0), (600.0, 40.0, 200.0, 80.0), (30.0, 480.0, 150.0, 60.0), (640.0, 500.0, 180.0, 70.0)] {
        let neo = neo_tu_hop(a4_ngang, hop, None, TrangNeo::Cuoi);
        let lai = hop_neo(a4_ngang, &neo);
        for (x, y) in [(hop.0, lai.0), (hop.1, lai.1), (hop.2, lai.2), (hop.3, lai.3)] {
            assert!((x - y).abs() < 1e-6, "{hop:?} → {neo:?} → {lai:?}");
        }
    }
    // Dấu neo góc dưới phải giữ 14 mm tới mép trên A4 lẫn A3
    let neo = BoDau::default().chung;
    for kich in [A4, (842.0, 1191.0)] {
        let (x, y, w, h) = hop_neo(kich, &neo);
        assert!(((kich.0 - x - w) / MM - LE_GOC_MM).abs() < 1e-6 && ((kich.1 - y - h) / MM - LE_GOC_MM).abs() < 1e-6, "{kich:?}");
    }
    // Dấu to hơn trang thì co lại trong trang
    let (x, y, w, h) = hop_neo((100.0, 100.0), &neo);
    assert!(x >= 0.0 && y >= 0.0 && x + w <= 100.0 + 1e-9 && y + h <= 100.0 + 1e-9);
}

#[test]
fn doi_co_giu_canh_doi_dien_khong_duoi_muc_nho_nhat_va_khong_ra_ngoai_trang() {
    let hop = (100.0, 100.0, 200.0, 100.0);
    assert_eq!(doi_co(A4, hop, (1, 1), (50.0, 20.0)), (100.0, 100.0, 250.0, 120.0));
    assert_eq!(doi_co(A4, hop, (-1, 0), (-30.0, 999.0)), (70.0, 100.0, 230.0, 100.0));
    let nho = doi_co(A4, hop, (1, 1), (-999.0, -999.0));
    assert!((nho.2 - 10.0 * MM).abs() < 1e-9 && (nho.3 - 10.0 * MM).abs() < 1e-9, "{nho:?}");
    let to = doi_co(A4, hop, (1, 1), (9999.0, 9999.0));
    assert!((to.0 + to.2 - A4.0).abs() < 1e-9 && (to.1 + to.3 - A4.1).abs() < 1e-9);
    assert_eq!(ep_hop(A4, (-50.0, 900.0, 100.0, 50.0)), (0.0, 792.0, 100.0, 50.0));
}

/// Đặt dấu neo ở trang 2, ký thật, rồi đọc khung trong file đã ký: mép trên và mép gần góc neo phải đúng chỗ (sai số
/// ≤ 1 mm) trên trang dọc, ngang và xoay.
#[test]
fn dau_neo_o_trang_2_nam_dung_cho_trong_file_da_ky() {
    use crate::chuc_nang::ky_so::core::ky::sign_pdf;
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
    use crate::chuc_nang::ky_so::core::pdf::quet_chu_ky::scan;

    let cfg = CauHinhKySo { hien_thi: SignatureMode::Text, ..CauHinhKySo::default() };
    let pki = TestPki::new();
    let key = pki.software_key();
    for goc in [Anchor::Tl, Anchor::Tr] {
        let neo = DauNeo { goc, le_mm: (20.0, 15.0), co_mm: (80.0, 30.0), trang: TrangNeo::So(2) };
        for (ten, rong, cao, xoay) in [("doc", 595.0, 842.0, 0), ("ngang", 842.0, 595.0, 0), ("xoay90", 595.0, 842.0, 90), ("xoay270", 595.0, 842.0, 270)] {
            let mut t = vec![TrangThu::a4(), TrangThu::a4(), TrangThu::a4()];
            t[1] = TrangThu { rong, cao, xoay, chu: Vec::new() };
            let nguon = pdf_thu(&t);
            let nguoi = crate::chuc_nang::ky_so::core::lo::bo_tri_file::NguoiKy { ten: "Nguyễn Văn Thử".into(), ..Default::default() };
            let yc = dung_yeu_cau_neo(&nguon, &nguoi, &cfg, &Default::default(), &neo, 1_795_057_200, "30/11/2026 10:00").unwrap();
            assert_eq!(yc.widgets.len(), 1, "{ten}");
            let da_ky = sign_pdf(&nguon, &yc, &key, std::slice::from_ref(&pki.ca), None).unwrap();
            let truong = scan(&da_ky.bytes).unwrap();
            let p = truong[0].placement.unwrap_or_else(|| panic!("{ten}: không đọc được khung"));
            assert_eq!(truong[0].page, Some(2), "{ten}");
            let (rong_hien, cao_hien) = if xoay % 180 == 90 { (cao, rong) } else { (rong, cao) };
            let le_ngang = if goc == Anchor::Tl { p.x_ratio * rong_hien } else { (1.0 - p.x_ratio - p.width_ratio) * rong_hien };
            assert!((le_ngang / MM - 20.0).abs() <= 1.0, "{ten} {goc:?}: lề ngang {} mm", le_ngang / MM);
            assert!((p.y_ratio * cao_hien / MM - 15.0).abs() <= 1.0, "{ten} {goc:?}: lề trên {} mm", p.y_ratio * cao_hien / MM);
            // Khối hiển thị đúng bằng khung dấu, kể cả khi dấu chỉ có chữ
            let (rong_mm, cao_mm) = (p.width_ratio * rong_hien / MM, p.height_ratio * cao_hien / MM);
            assert!((rong_mm - 80.0).abs() <= 0.5 && (cao_mm - 30.0).abs() <= 0.5, "{ten} {goc:?}: khung {rong_mm} × {cao_mm} mm");
        }
    }
}


/// Dấu bố cục tự do có hai ảnh và chữ: ký thật, khối hiển thị gồm đủ hai ảnh và chữ, chữ ký vừa ký vẫn đạt.
#[test]
fn dau_tu_do_hai_anh_va_chu_ky_duoc_va_co_du_cac_phan() {
    use crate::chuc_nang::ky_so::core::cau_hinh::{BoCucTuDo, DongHien};
    use crate::chuc_nang::ky_so::core::ky::sign_pdf;
    use crate::chuc_nang::ky_so::core::lo::bo_tri_file::{nap_bo_anh, NguoiKy};
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
    use crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::WidgetContent;
    use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::PartBox;

    let d = std::env::temp_dir().join(format!("sohoa_sm_ks_hai_anh_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let anh = |ten: &str, mau: [u8; 4]| {
        let p = d.join(ten);
        image::RgbaImage::from_pixel(40, 20, image::Rgba(mau)).save(&p).unwrap();
        p.display().to_string()
    };
    let o = |x, y, w, h| PartBox { x, y, w, h };
    let cfg = CauHinhKySo {
        hien_thi: SignatureMode::ImageAndText,
        anh: anh("dau.png", [200, 0, 0, 255]),
        anh2: anh("chu_ky.png", [0, 0, 200, 255]),
        dau_o: Some(BoCucTuDo { anh: o(0.0, 0.0, 0.3, 1.0), anh2: o(0.3, 0.0, 0.3, 1.0), chu: o(0.6, 0.0, 0.4, 1.0), chu_giua: true }),
        dong: DongHien { ky_boi: true, chuc_vu: true, co_quan: true, ngay: true, ly_do: false },
        an_tieu_de: false,
        ..CauHinhKySo::default()
    };
    let bo_anh = nap_bo_anh(&cfg).unwrap();
    assert!(bo_anh.chinh.is_some() && bo_anh.phu.is_some());
    let nguoi = NguoiKy { ten: "Nguyễn Văn Thử".into(), chuc_vu: "Chủ tịch".into(), co_quan: "UBND xã Tân Lập".into() };
    let nguon = pdf_thu(&[TrangThu::a4()]);
    let neo = DauNeo { goc: Anchor::Br, le_mm: (14.0, 14.0), co_mm: (90.0, 30.0), trang: TrangNeo::Cuoi };
    let yc = dung_yeu_cau_neo(&nguon, &nguoi, &cfg, &bo_anh, &neo, 1_795_057_200, "30/11/2026 10:00").unwrap();
    let WidgetContent::Parts { images, text } = &yc.widgets[0].content else { panic!("dấu neo phải dựng khối ghép từng phần") };
    assert_eq!(images.len(), 2);
    let chu = text.as_ref().unwrap();
    assert_eq!(chu.lines, ["Ký bởi: Nguyễn Văn Thử", "Chức vụ: Chủ tịch", "Cơ quan: UBND xã Tân Lập", "Ngày ký: 30/11/2026 10:00"]);
    assert!(chu.center);
    let pki = TestPki::new();
    let da_ky = sign_pdf(&nguon, &yc, &pki.software_key(), std::slice::from_ref(&pki.ca), None).unwrap();
    let co = |kim: &[u8]| da_ky.bytes.windows(kim.len()).any(|w| w == kim);
    assert!(co(b"/Im1") && co(b"/Im2") && co(b"/F1"), "khối hiển thị phải có hai ảnh và font");
    // Chỉ dấu: không còn chữ; Chỉ thông tin: không còn ảnh
    let chi_dau = CauHinhKySo { hien_thi: SignatureMode::Image, ..cfg.clone() };
    let yc = dung_yeu_cau_neo(&nguon, &nguoi, &chi_dau, &bo_anh, &neo, 1_795_057_200, "x").unwrap();
    assert!(matches!(&yc.widgets[0].content, WidgetContent::Parts { images, text: None } if images.len() == 2));
    let chi_chu = CauHinhKySo { hien_thi: SignatureMode::Text, ..cfg.clone() };
    let yc = dung_yeu_cau_neo(&nguon, &nguoi, &chi_chu, &bo_anh, &neo, 1_795_057_200, "x").unwrap();
    assert!(matches!(&yc.widgets[0].content, WidgetContent::Parts { images, text: Some(_) } if images.is_empty()));
    let _ = std::fs::remove_dir_all(&d);
}

/// Dòng dài hơn ô chữ thì xuống dòng tại khoảng trắng, giữ nguyên cỡ chữ; dòng vừa ô thì để nguyên.
#[test]
fn chu_dai_hon_o_thi_xuong_dong_khong_thu_nho() {
    use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::{wrap_lines, FontData};
    let Ok(font) = FontData::load("Times New Roman") else { return };
    let dong = vec!["Ký bởi: Nguyễn Văn Thử".to_owned(), "Cơ quan: Ủy ban nhân dân xã Tân Lập huyện Hướng Hóa tỉnh Quảng Trị".to_owned()];
    let (rong_ngan, _) = font.measure(&dong[..1], 10.0).unwrap();
    let ra = wrap_lines(&font, &dong, 10.0, rong_ngan + 1.0).unwrap();
    assert_eq!(ra[0], dong[0]);
    assert!(ra.len() > 2, "dòng dài được ngắt: {ra:?}");
    assert_eq!(ra[1..].join(" "), dong[1], "không mất chữ nào");
    for d in &ra {
        assert!(font.measure(std::slice::from_ref(d), 10.0).unwrap().0 <= rong_ngan + 1.0, "{d}");
    }
}
