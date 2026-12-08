use super::*;
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use std::path::{Path, PathBuf};

const R: usize = 317; // lẻ so với khối 8 và MCU 16
const C: usize = 233;

#[derive(Clone, Copy, Debug)]
enum Kieu {
    Mau420,
    Mau444,
    Xam,
    LuyTien,
    Restart,
    Cmyk,
}
const TAT_CA: [Kieu; 6] = [Kieu::Mau420, Kieu::Mau444, Kieu::Xam, Kieu::LuyTien, Kieu::Restart, Kieu::Cmyk];

fn nhieu(x: usize, y: usize) -> u8 {
    ((x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)).wrapping_add(x * y) >> 7) as u8 % 7
}

/// Trang chữ: nền sáng có nhiễu, dòng chữ đen có mép chuyển tiếp. RGB `R × C`.
fn trang_chu() -> Vec<[u8; 3]> {
    let mut px = vec![[0u8; 3]; R * C];
    for y in 0..C {
        for x in 0..R {
            let dong = (y % 24) >= 8 && (y % 24) < 14 && x > 10;
            let g = if dong && x % 40 < 30 {
                28 + nhieu(x, y)
            } else if dong && x % 40 == 30 {
                170
            } else {
                236 + nhieu(x, y)
            };
            px[y * R + x] = [g, g, g];
        }
    }
    px
}

fn trang_dau_do() -> Vec<[u8; 3]> {
    let mut px = trang_chu();
    for y in 0..C {
        for x in 0..R {
            if (x as i32 - 250).pow(2) + (y as i32 - 60).pow(2) < 26 * 26 {
                px[y * R + x] = [205, 30 + nhieu(x, y), 35];
            }
        }
    }
    px
}

fn trang_chu_ky_xanh() -> Vec<[u8; 3]> {
    let mut px = trang_chu();
    for x in 120..200 {
        for dy in 0..3usize {
            let y = 190 + ((x - 120) / 9) % 4 + dy;
            px[y * R + x] = [25, 45, 175];
        }
    }
    px
}

/// Trang xám kiểu ảnh chụp: dải chuyển sắc xám trung gian phẳng lớn + chữ.
fn trang_xam_anh() -> Vec<[u8; 3]> {
    let mut px = trang_chu();
    for y in 20..150 {
        for x in 30..200 {
            let g = (110 + (x - 30) / 4 + (y - 20) / 6) as u8 + nhieu(x, y);
            px[y * R + x] = [g, g, g];
        }
    }
    px
}

fn trang_mau() -> Vec<[u8; 3]> {
    (0..R * C).map(|i| [(i % R * 255 / R) as u8, (i / R * 255 / C) as u8, 120 + nhieu(i % R, i / R)]).collect()
}

fn ma_hoa(px: &[[u8; 3]], kieu: Kieu, chat_luong: u8) -> Vec<u8> {
    let (du_lieu, mau): (Vec<u8>, ColorType) = match kieu {
        Kieu::Xam => (px.iter().map(|p| p[0]).collect(), ColorType::Luma),
        Kieu::Cmyk => (px.iter().flat_map(|p| [p[0], p[1], p[2], p[0] % 5]).collect(), ColorType::Cmyk),
        _ => (px.iter().flatten().copied().collect(), ColorType::Rgb),
    };
    let mut ra = Vec::new();
    let mut enc = Encoder::new(&mut ra, chat_luong);
    match kieu {
        Kieu::Mau420 | Kieu::LuyTien | Kieu::Restart => enc.set_sampling_factor(SamplingFactor::F_2_2),
        Kieu::Mau444 => enc.set_sampling_factor(SamplingFactor::F_1_1),
        _ => {}
    }
    if matches!(kieu, Kieu::LuyTien) {
        enc.set_progressive(true);
    }
    if matches!(kieu, Kieu::Restart) {
        enc.set_restart_interval(5);
    }
    enc.encode(&du_lieu, R as u16, C as u16, mau).unwrap();
    ra
}

/// Mọi hệ số theo thành phần: `(thành phần, hệ số, bảng lượng tử)`.
fn he_so(dct: &[u8]) -> Vec<(usize, Vec<i16>, [u16; 64])> {
    let mut v: Vec<(usize, Vec<i16>, [u16; 64])> = Vec::new();
    jpeg::duyet_khoi(dct, 0, |tp, hs, q| {
        if v.last().is_none_or(|l| l.0 != tp) {
            v.push((tp, Vec::new(), *q));
        }
        v.last_mut().unwrap().1.extend_from_slice(hs);
    })
    .unwrap();
    v
}

fn giai_ma(dct: &[u8]) -> Vec<u8> {
    use zune_core::bytestream::ZCursor;
    zune_jpeg::JpegDecoder::new(ZCursor::new(dct)).decode().unwrap()
}

fn giai_ma_y(dct: &[u8]) -> Vec<u8> {
    giai_ma_luma(dct, R as u32, C as u32).unwrap()
}

// --- PDF mẫu: mỗi trang một ảnh JPEG (khổ trang = số điểm ảnh) ---

fn pdf_cac_anh(anh: &[(&[u8], &str)]) -> Vec<u8> {
    let mut ra: Vec<u8> = b"%PDF-1.5\n".to_vec();
    let mut vt = vec![0usize; 3 + anh.len() * 3];
    let ghi = |ra: &mut Vec<u8>, vt: &mut Vec<usize>, so: usize, nd: &[u8]| {
        vt[so] = ra.len();
        ra.extend_from_slice(format!("{so} 0 obj\n").as_bytes());
        ra.extend_from_slice(nd);
        ra.extend_from_slice(b"\nendobj\n");
    };
    ghi(&mut ra, &mut vt, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: String = (0..anh.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    ghi(&mut ra, &mut vt, 2, format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", anh.len()).as_bytes());
    for (i, (jpeg, cs)) in anh.iter().enumerate() {
        let (tr, nd, im) = (3 + i * 3, 4 + i * 3, 5 + i * 3);
        ghi(&mut ra, &mut vt, tr, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {R} {C}] /Contents {nd} 0 R /Resources << /XObject << /Im0 {im} 0 R >> >> >>").as_bytes());
        let ndung = format!("q {R} 0 0 {C} 0 0 cm /Im0 Do Q");
        ghi(&mut ra, &mut vt, nd, format!("<< /Length {} >>\nstream\n{ndung}\nendstream", ndung.len()).as_bytes());
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {R} /Height {C} /ColorSpace /{cs} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpeg.len()).into_bytes();
        o.extend_from_slice(jpeg);
        o.extend_from_slice(b"\nendstream");
        ghi(&mut ra, &mut vt, im, &o);
    }
    let xref = ra.len();
    ra.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", vt.len()).as_bytes());
    for o in &vt[1..] {
        ra.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    ra.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", vt.len()).as_bytes());
    ra
}

/// Vẽ trang `trang` (từ 0) ở 72 dpi: 1 điểm PDF = 1 điểm ảnh.
fn ve(pdf: &[u8], trang: i32) -> crate::chung::pdf::anh::Anh {
    let doc = mupdf::pdf::PdfDocument::from_bytes(pdf).unwrap();
    crate::chung::pdf::render::render_rgb(&doc.load_page(trang).unwrap(), 72.0).unwrap()
}

fn sai_so_tb(a: &[u8], b: &[u8]) -> u64 {
    a.iter().zip(b).map(|(&p, &q)| u64::from(p.abs_diff(q))).sum::<u64>() / a.len() as u64
}

fn thu_muc_tam(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sohoa_nen_anh_{ten}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ghi_pdf(d: &Path, ten: &str, anh: &[(&[u8], &str)]) -> PathBuf {
    let p = d.join(ten);
    std::fs::write(&p, pdf_cac_anh(anh)).unwrap();
    p
}

/// `(bộ lọc, không gian màu, rộng, cao)` của ảnh đầu tiên trên trang `i` (từ 0) của file.
fn anh_dau(doc: &mupdf::pdf::PdfDocument, i: i32) -> (String, String, usize, usize, usize) {
    let tn = doc.find_page(i).unwrap().get_dict("Resources").unwrap().unwrap().get_dict("XObject").unwrap().unwrap();
    let (_, im) = tn.dict_iter().unwrap().next().unwrap().unwrap();
    let ten = |k| String::from_utf8(im.get_dict(k).unwrap().unwrap().as_name().unwrap()).unwrap();
    let so = |k| im.get_dict(k).unwrap().unwrap().as_int().unwrap() as usize;
    (ten("Filter"), ten("ColorSpace"), so("Width"), so("Height"), im.read_raw_stream().unwrap().len())
}

// --- Mức 1 ---

#[test]
fn toi_uu_giu_nguyen_he_so_va_diem_anh_va_khong_to_hon() {
    for kieu in TAT_CA {
        let goc = ma_hoa(&trang_chu(), kieu, 80);
        let ra = toi_uu_khong_mat(&goc).unwrap().unwrap_or_else(|| panic!("{kieu:?}: Huffman chuẩn của jpeg-encoder phải tối ưu được"));
        assert!(ra.len() < goc.len(), "{kieu:?}");
        assert_eq!(he_so(&goc), he_so(&ra), "{kieu:?}: hệ số + bảng lượng tử phải giữ nguyên");
        if !matches!(kieu, Kieu::Cmyk) {
            assert_eq!(giai_ma(&goc), giai_ma(&ra), "{kieu:?}: zune-jpeg giải ra khác điểm ảnh");
        }
        let co = |d: &[u8], m: u8| d.windows(2).any(|w| w == [0xFF, m]);
        assert_eq!(co(&goc, 0xC2), co(&ra, 0xC2), "{kieu:?}: progressive");
        assert_eq!(co(&goc, 0xDD), co(&ra, 0xDD), "{kieu:?}: restart");
    }
}

#[test]
fn toi_uu_mupdf_ve_giong_het_ca_cmyk() {
    for (kieu, cs) in [(Kieu::Mau420, "DeviceRGB"), (Kieu::Mau444, "DeviceRGB"), (Kieu::Xam, "DeviceGray"), (Kieu::LuyTien, "DeviceRGB"), (Kieu::Cmyk, "DeviceCMYK")] {
        let goc = ma_hoa(&trang_mau(), kieu, 85);
        let ra = toi_uu_khong_mat(&goc).unwrap().unwrap();
        let (a, b) = (ve(&pdf_cac_anh(&[(&goc, cs)]), 0), ve(&pdf_cac_anh(&[(&ra, cs)]), 0));
        assert_eq!((a.rong, a.cao), (R, C));
        assert!(a.du_lieu == b.du_lieu, "{kieu:?}: MuPDF vẽ khác");
    }
}

#[test]
fn toi_uu_dau_vao_hong_khong_panic() {
    assert!(toi_uu_khong_mat(b"khong phai jpeg").is_err());
    let goc = ma_hoa(&trang_chu(), Kieu::Mau420, 80);
    let _ = toi_uu_khong_mat(&goc[..goc.len() / 3]); // cắt cụt: chỉ cần không panic
}

// --- Phân loại ---

#[test]
fn phan_loai_dung_nhan() {
    let ca = |px: &[[u8; 3]], kieu| phan_loai_mau(&ma_hoa(px, kieu, 80)).unwrap();
    for kieu in [Kieu::Mau420, Kieu::Mau444, Kieu::Xam] {
        assert_eq!(ca(&trang_chu(), kieu), LoaiMau::DenTrang, "{kieu:?}: trang chữ");
        assert_eq!(ca(&trang_xam_anh(), kieu), LoaiMau::Xam, "{kieu:?}: xám có vùng ảnh");
    }
    for kieu in [Kieu::Mau420, Kieu::Mau444, Kieu::LuyTien] {
        assert_eq!(ca(&trang_mau(), kieu), LoaiMau::Mau, "{kieu:?}: trang màu");
        assert_eq!(ca(&trang_dau_do(), kieu), LoaiMau::Mau, "{kieu:?}: dấu đỏ không được xếp xám");
        assert_eq!(ca(&trang_chu_ky_xanh(), kieu), LoaiMau::Mau, "{kieu:?}: chữ ký xanh không được xếp xám");
    }
    assert_eq!(ca(&trang_chu(), Kieu::Cmyk), LoaiMau::Mau, "CMYK không đụng tới");
    assert_eq!(ca(&trang_chu(), Kieu::LuyTien), LoaiMau::DenTrang, "progressive vẫn nhận");
}

#[test]
fn phan_loai_giay_ngao_vang_nhe_dong_deu_van_la_khong_mau() {
    // Chữ cũng ngả theo nền (như bản quét giấy cũ): chroma đồng đều toàn trang
    let px: Vec<[u8; 3]> = trang_chu().iter().map(|p| [p[0], p[0].saturating_sub(4), p[0].saturating_sub(12)]).collect();
    assert_ne!(phan_loai_mau(&ma_hoa(&px, Kieu::Mau444, 80)).unwrap(), LoaiMau::Mau);
}

// --- Mức 2: xám ---

#[test]
fn sang_xam_giu_kenh_sang_giam_dung_luong() {
    for kieu in [Kieu::Mau420, Kieu::Mau444, Kieu::LuyTien, Kieu::Restart] {
        let px = trang_xam_anh();
        let goc = ma_hoa(&px, kieu, 85);
        let xam = sang_xam(&goc).unwrap();
        assert!(xam.len() * 100 < goc.len() * 85, "{kieu:?}: {} → {}", goc.len(), xam.len());
        let tt = jpeg::doc_thong_tin(&xam).unwrap();
        assert_eq!((tt.rong as usize, tt.cao as usize, tt.so_tp, tt.khong_gian), (R, C, 1, jpeg::KhongGianJpeg::Xam), "{kieu:?}");
        let y_xam = giai_ma_y(&xam);
        // Hệ số + bảng lượng tử của kênh Y giữ nguyên tuyệt đối → giải mã ra đúng kênh Y của gốc
        assert_eq!(he_so(&goc)[0], he_so(&xam)[0], "{kieu:?}: hệ số / bảng lượng tử kênh Y phải giống hệt");
        let y_goc = giai_ma_y(&goc);
        let lech_y = y_goc.iter().zip(&y_xam).map(|(&a, &b)| a.abs_diff(b)).max().unwrap();
        assert!(lech_y <= 2, "{kieu:?}: kênh sáng khác kênh Y của gốc {lech_y}");
        let lech = y_xam.iter().zip(&px).map(|(&a, p)| a.abs_diff(p[0])).max().unwrap();
        assert!(lech <= 24, "{kieu:?}: lệch sáng tối so với điểm xám nguồn: {lech}");
        let (a, b) = (ve(&pdf_cac_anh(&[(&goc, "DeviceRGB")]), 0), ve(&pdf_cac_anh(&[(&xam, "DeviceGray")]), 0));
        assert_eq!((a.rong, a.cao), (b.rong, b.cao));
        assert!(sai_so_tb(&a.du_lieu, &b.du_lieu) <= 1, "{kieu:?}: MuPDF vẽ khác nhiều");
    }
}

#[test]
fn sang_xam_tu_choi_nguon_khong_phai_ycbcr() {
    assert!(sang_xam(&ma_hoa(&trang_chu(), Kieu::Xam, 80)).is_err());
    assert!(sang_xam(&ma_hoa(&trang_chu(), Kieu::Cmyk, 80)).is_err());
}

// --- Mức 2: G4 ---

fn nhi_phan_mau() -> Vec<u8> {
    let mut v = vec![255u8; R * C];
    for y in 0..C {
        for x in 0..R {
            if (y % 24) >= 8 && (y % 24) < 14 && x % 40 < 30 && x > 10 || (x as i32 - 100).pow(2) + (y as i32 - 150).pow(2) < 900 {
                v[y * R + x] = 0;
            }
        }
    }
    v
}

#[test]
fn g4_giai_ma_bang_fax_khop_tung_bit() {
    let nhi = nhi_phan_mau();
    let g4 = sang_g4(&nhi, R, C).unwrap();
    assert!(g4.len() * 20 < nhi.len() / 8, "G4 phải nhỏ hơn nhiều so với bitmap thô: {}", g4.len());
    let mut giai = Vec::new();
    fax::decoder::decode_g4(g4.iter().copied(), R as u16, Some(C as u16), |t| {
        giai.extend(fax::decoder::pels(t, R as u16).map(|c| if c == fax::Color::Black { 0u8 } else { 255 }));
    })
    .unwrap();
    assert!(giai == nhi, "fax giải ra khác bitmap");
    assert!(sang_g4(&nhi[..10], R, C).is_err());
    assert!(sang_g4(&nhi, 70_000, 1).is_err(), "rộng quá 65535");
}

// --- Cả đường chép trang ---

#[test]
fn cat_nen_tat_giong_het_duong_cu() {
    let d = thu_muc_tam("tat");
    let a = ma_hoa(&trang_chu(), Kieu::Mau420, 80);
    let b = ma_hoa(&trang_mau(), Kieu::Xam, 80);
    let nguon = ghi_pdf(&d, "nguon.pdf", &[(&a, "DeviceRGB"), (&b, "DeviceGray")]);
    let (cu, moi) = (d.join("cu.pdf"), d.join("moi.pdf"));
    crate::chung::pdf::cat::cat_bang_ghep(&nguon, &[(1, 0), (2, 90)], &cu).unwrap();
    crate::chung::pdf::cat::cat_bang_ghep_nen(&nguon, &[(1, 0), (2, 90)], &moi, &CauHinhNen::TAT).unwrap();
    assert_eq!(std::fs::read(&cu).unwrap(), std::fs::read(&moi).unwrap(), "nén tắt phải ra đúng từng byte như đường cũ");
    for t in 1..=2 {
        assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&moi, t), crate::chung::pdf::cat::hash_anh_trang(&nguon, t), "trang {t}: luồng ảnh phải chép nguyên");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn cat_nen_muc_1_diem_anh_giong_het_va_nho_hon() {
    let d = thu_muc_tam("m1");
    let a = ma_hoa(&trang_mau(), Kieu::Mau420, 80);
    let b = ma_hoa(&trang_chu(), Kieu::Xam, 80);
    let nguon = ghi_pdf(&d, "nguon.pdf", &[(&a, "DeviceRGB"), (&b, "DeviceGray")]);
    let ra = d.join("ra.pdf");
    // Trang 1 lặp hai lần: ảnh dùng chung chỉ nén một lần
    crate::chung::pdf::cat::cat_bang_ghep_nen(&nguon, &[(1, 0), (2, 0), (1, 0)], &ra, &CauHinhNen::default()).unwrap();
    let (pn, pr) = (std::fs::read(&nguon).unwrap(), std::fs::read(&ra).unwrap());
    for (t_nguon, t_ra) in [(0, 0), (1, 1), (0, 2)] {
        assert!(ve(&pn, t_nguon).du_lieu == ve(&pr, t_ra).du_lieu, "trang ra {}: MuPDF vẽ khác nguồn", t_ra + 1);
    }
    let doc = mupdf::pdf::PdfDocument::open(ra.to_str().unwrap()).unwrap();
    let (f0, _, w0, h0, byte0) = anh_dau(&doc, 0);
    let (_, _, _, _, byte1) = anh_dau(&doc, 1);
    assert_eq!((f0.as_str(), w0, h0), ("DCTDecode", R, C));
    assert!(byte0 < a.len() && byte1 < b.len(), "{byte0}/{} {byte1}/{}", a.len(), b.len());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn cat_nen_muc_2_giu_kich_thuoc_dung_loai_dau_do_con_mau() {
    let cau_hinh = CauHinhNen { toi_uu_khong_mat: true, tu_nhan_xam_den_trang: true };
    let d = thu_muc_tam("m2");
    let chu = ma_hoa(&trang_chu(), Kieu::Mau420, 80); // đen trắng, lưu YCbCr
    let anh = ma_hoa(&trang_xam_anh(), Kieu::Mau420, 80); // xám
    let do_ = ma_hoa(&trang_dau_do(), Kieu::Mau420, 80); // có dấu đỏ
    let nguon = ghi_pdf(&d, "nguon.pdf", &[(&chu, "DeviceRGB"), (&anh, "DeviceRGB"), (&do_, "DeviceRGB")]);
    let ra = d.join("ra.pdf");
    crate::chung::pdf::cat::cat_bang_ghep_nen(&nguon, &[(1, 0), (2, 0), (3, 0)], &ra, &cau_hinh).unwrap();
    let doc = mupdf::pdf::PdfDocument::open(ra.to_str().unwrap()).unwrap();
    let mut loai = Vec::new();
    for i in 0..3 {
        let mb = doc.find_page(i).unwrap().get_dict("MediaBox").unwrap().unwrap();
        let so = |k| mb.get_array(k).unwrap().unwrap().as_float().unwrap() as usize;
        assert_eq!((so(2), so(3)), (R, C), "khổ trang giữ nguyên");
        let (f, cs, w, h, _) = anh_dau(&doc, i);
        assert_eq!((w, h), (R, C), "số điểm ảnh giữ nguyên");
        loai.push((f, cs));
    }
    assert_eq!(loai[0], ("CCITTFaxDecode".to_string(), "DeviceGray".to_string()));
    assert_eq!(loai[1], ("DCTDecode".to_string(), "DeviceGray".to_string()));
    assert_eq!(loai[2], ("DCTDecode".to_string(), "DeviceRGB".to_string()), "trang có dấu đỏ giữ màu");
    let (pn, pr) = (std::fs::read(&nguon).unwrap(), std::fs::read(&ra).unwrap());
    // G4: MuPDF vẽ ra chỉ đen / trắng, trùng bản nhị phân hoá của ảnh gốc (≤ 0,1 % điểm lệch)
    let (a, b) = (ve(&pn, 0), ve(&pr, 0));
    let lech = a.du_lieu.chunks(3).zip(b.du_lieu.chunks(3)).filter(|(p, q)| (p[0] < 128) != (q[0] < 128)).count();
    assert!(lech * 1000 < R * C, "G4 lệch {lech} điểm");
    assert!(b.du_lieu.iter().all(|&v| v == 0 || v == 255), "G4 phải chỉ có đen / trắng");
    // Xám: sáng tối khớp bản màu gốc
    let (a, b) = (ve(&pn, 1), ve(&pr, 1));
    assert!(sai_so_tb(&a.du_lieu, &b.du_lieu) <= 1, "trang xám lệch nhiều");
    // Dấu đỏ: chỉ tối ưu không mất → điểm ảnh giống hệt
    assert!(ve(&pn, 2).du_lieu == ve(&pr, 2).du_lieu);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ap_nen_chi_dong_vao_dct_don_va_bo_qua_anh_co_decode() {
    let goc = ma_hoa(&trang_chu(), Kieu::Mau420, 80);
    let mk = |co_decode, la_dct| LuongAnh { du_lieu: &goc, rong: R as u32, cao: C as u32, kenh: KenhPdf::Rgb, la_dct_8bit: la_dct, co_decode_hoac_mat_na: co_decode };
    let cfg = CauHinhNen { toi_uu_khong_mat: false, tu_nhan_xam_den_trang: true };
    assert!(matches!(ap_nen(&mk(false, true), &cfg).unwrap(), Some(LuongMoi::G4(_))));
    assert_eq!(ap_nen(&mk(true, true), &cfg).unwrap(), None, "có /Decode: không đổi kênh");
    assert_eq!(ap_nen(&mk(false, false), &cfg).unwrap(), None, "không phải DCT 8 bit");
    assert_eq!(ap_nen(&mk(false, true), &CauHinhNen::TAT).unwrap(), None);
    let lech = LuongAnh { rong: R as u32 + 1, ..mk(false, true) };
    assert_eq!(ap_nen(&lech, &CauHinhNen::default()).unwrap(), None, "khai báo kích thước lệch: giữ nguyên");
}

#[test]
fn uoc_luong_khong_ghi_gi_va_khop_ket_qua_thuc() {
    let d = thu_muc_tam("uoc");
    let a = ma_hoa(&trang_mau(), Kieu::Mau420, 80);
    let nguon = ghi_pdf(&d, "nguon.pdf", &[(&a, "DeviceRGB")]);
    let doc = mupdf::pdf::PdfDocument::open(nguon.to_str().unwrap()).unwrap();
    let tk = uoc_luong(&doc, &[1], &CauHinhNen::default()).unwrap();
    assert_eq!((tk.anh, tk.toi_uu, tk.byte_truoc), (1, 1, a.len() as u64));
    assert!(tk.byte_sau < tk.byte_truoc);
    assert_eq!(uoc_luong(&doc, &[1], &CauHinhNen::TAT).unwrap(), ThongKeNen::default());
    let ra = d.join("ra.pdf");
    crate::chung::pdf::cat::cat_bang_ghep_nen(&nguon, &[(1, 0)], &ra, &CauHinhNen::default()).unwrap();
    let (_, _, _, _, byte_ra) = anh_dau(&mupdf::pdf::PdfDocument::open(ra.to_str().unwrap()).unwrap(), 0);
    assert_eq!(byte_ra as u64, tk.byte_sau, "ước lượng phải bằng dung lượng ảnh thực sau nén");
    let _ = std::fs::remove_dir_all(&d);
}

// --- Đo thời gian: cargo test --release chung::pdf::nen_anh::tests::do_a4 -- --ignored --nocapture ---

#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn do_a4_300dpi() {
    use std::time::Instant;
    let (w, h) = (2480usize, 3508usize);
    let tao = |dau_do: bool| {
        let mut px = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let ch = (y % 80) >= 30 && (y % 80) < 52 && x % 90 < 70 && x > 200;
                let g = if ch { 30 + nhieu(x, y) } else { 236 + nhieu(x, y) };
                if dau_do && (x as i32 - 1900).pow(2) + (y as i32 - 500).pow(2) < 90 * 90 {
                    px.extend([200, 40, 40]);
                } else {
                    px.extend([g, g, g]);
                }
            }
        }
        let mut ra = Vec::new();
        let mut e = Encoder::new(&mut ra, 75);
        e.set_sampling_factor(SamplingFactor::F_2_2);
        e.encode(&px, w as u16, h as u16, ColorType::Rgb).unwrap();
        ra
    };
    for (ten, dau_do) in [("đen trắng (lưu YCbCr)", false), ("có dấu đỏ", true)] {
        let goc = tao(dau_do);
        println!("--- {ten}: gốc {} byte", goc.len());
        let t = Instant::now();
        let m1 = toi_uu_khong_mat(&goc).unwrap();
        println!("Mức 1 (Huffman tối ưu): {:?} → {:?} byte", t.elapsed(), m1.as_ref().map(Vec::len));
        let t = Instant::now();
        let loai = phan_loai_mau(&goc).unwrap();
        println!("phân loại: {:?} → {loai:?}", t.elapsed());
        let t = Instant::now();
        let xam = sang_xam(&goc).unwrap();
        println!("sang xám (hệ số Y): {:?} → {} byte", t.elapsed(), xam.len());
        let luong = LuongAnh { du_lieu: &goc, rong: w as u32, cao: h as u32, kenh: KenhPdf::Rgb, la_dct_8bit: true, co_decode_hoac_mat_na: false };
        for (ten_cau_hinh, cfg) in [("Mức 1", CauHinhNen::default()), ("Mức 1+2", CauHinhNen { toi_uu_khong_mat: true, tu_nhan_xam_den_trang: true })] {
            let t = Instant::now();
            let kq = ap_nen(&luong, &cfg).unwrap();
            let loai = kq.as_ref().map(|k| match k {
                LuongMoi::Dct(_) => "DCT",
                LuongMoi::DctXam(_) => "DCT xám",
                LuongMoi::G4(_) => "G4",
            });
            println!("{ten_cau_hinh} trọn gói: {:?} → {loai:?} {:?} byte", t.elapsed(), kq.as_ref().map(LuongMoi::so_byte));
        }
    }
}
