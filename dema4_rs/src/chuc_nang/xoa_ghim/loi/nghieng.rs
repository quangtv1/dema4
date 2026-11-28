//! Đo góc nghiêng của trang scan (chữ / dòng kẻ lệch so với ngang) bằng hình chiếu theo dòng (projection profile).
//!
//! Ảnh xám thu về ~1000 px, bỏ viền 3 %, lấy điểm tối hơn nền; với mỗi góc thử, đếm số điểm tối theo từng dòng
//! sau khi xoay — dòng chữ thẳng hàng cho các dòng đếm "nhọn" (tổng bình phương lớn nhất). Quét thô 0,5° trong ±5°
//! rồi tinh 0,1°. Quá ít mực, đỉnh không nổi bật hoặc góc dưới 0,3° → 0 (không chỉnh).
//!
//! Quy ước: kết quả đơn vị 0,1°, dương = cần xoay ảnh theo kim đồng hồ để chữ thẳng (cùng dấu với `ThaoTac` nghiêng).

// Lõi xuất / xem trước gọi tiếp (chưa có chỗ gọi ngoài test).
#![allow(dead_code)]

use crate::chung::pdf::anh::Anh;

/// Góc đo tối đa (đơn vị 0,1°): ±5°.
pub const GIOI_HAN: i16 = 50;
/// Dưới mức này (đơn vị 0,1°) coi như không nghiêng.
pub const NGHIENG_TOI_THIEU: i16 = 3;
/// Cạnh dài của ảnh dùng để đo (điểm ảnh).
const CANH_DO: usize = 1000;
/// Phần viền bỏ mỗi phía (viền đen scan, mép giấy).
const LE: f64 = 0.03;
/// Điểm tối hơn nền bấy nhiêu mức xám mới tính là mực.
const CHENH_MUC: i32 = 40;
/// Tỉ lệ mực tối thiểu trên vùng đo (dưới mức này: trang trắng / ít chữ → không đo).
const MUC_TOI_THIEU: f64 = 0.005;
/// Đỉnh phải trội hơn mức trung vị của các góc thô ít nhất ngần này lần, nếu không là ảnh không có dòng rõ.
const TY_SO_DINH: f64 = 1.05;
/// Dùng phần trăm này của luoc_do đồ xám làm "độ sáng nền".
const PHAN_VI_NEN: f64 = 0.90;
/// Độ phân giải render khi đo từ trang PDF.
const DPI_DO: f32 = 100.0;

/// Đo góc nghiêng của ảnh trang (RGB hoặc xám), đơn vị 0,1°; 0 = không nghiêng / không đo được.
pub fn do_nghieng(anh: &Anh) -> i16 {
    if anh.rong < 8 || anh.cao < 8 || anh.du_lieu.len() < anh.rong * anh.cao * anh.kenh.max(1) {
        return 0;
    }
    let xam = anh.sang_xam();
    let canh_dai = xam.rong.max(xam.cao);
    let xam = if canh_dai > CANH_DO { xam.thu_nho(CANH_DO as f32 / canh_dai as f32) } else { xam };
    let diem = diem_muc(&xam);
    let (rong, cao) = (xam.rong as f64, xam.cao as f64);
    if (diem.len() as f64) < MUC_TOI_THIEU * rong * cao {
        return 0;
    }
    let do_diem = |g: i16| diem_hinh_chieu(&diem, rong, cao, g as f64 / 10.0);

    // Thô: 0,5° trong ±5°
    let tho: Vec<(i16, f64)> = (-GIOI_HAN / 5..=GIOI_HAN / 5).map(|k| k * 5).map(|g| (g, do_diem(g))).collect();
    let (g_tho, d_tho) = tho.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
    let mut sap_xep: Vec<f64> = tho.iter().map(|t| t.1).collect();
    sap_xep.sort_by(f64::total_cmp);
    let trung_vi = sap_xep[sap_xep.len() / 2];
    if trung_vi <= 0.0 || d_tho / trung_vi < TY_SO_DINH {
        return 0;
    }
    // Tinh: 0,1° quanh đỉnh thô
    let (g_tot, _) = (g_tho - 4..=g_tho + 4)
        .filter(|g| g.abs() <= GIOI_HAN)
        .map(|g| (g, do_diem(g)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((g_tho, d_tho));
    if g_tot.abs() < NGHIENG_TOI_THIEU {
        0
    } else {
        g_tot
    }
}

/// Đo góc nghiêng của 1 trang PDF (render 100 dpi).
pub fn do_nghieng_trang(trang: &mupdf::Page) -> Result<i16, String> {
    Ok(do_nghieng(&crate::chung::pdf::render::render_rgb(trang, DPI_DO)?))
}

/// Như `do_nghieng_trang` nhưng đo trên trang đã xoay 90° `xoay` độ (0 / 90 / 180 / 270): đúng hướng của ảnh sẽ được
/// nghiêng khi xuất (xoay 90° chạy trước nghiêng).
pub fn do_nghieng_trang_da_xoay(trang: &mupdf::Page, xoay: u16) -> Result<i16, String> {
    let anh = crate::chung::pdf::render::render_rgb(trang, DPI_DO)?;
    Ok(do_nghieng(&super::bien_doi::xoay_90(anh, xoay)))
}

/// Toạ độ (so với tâm vùng đo) của các điểm mực trong vùng đã bỏ viền.
fn diem_muc(xam: &Anh) -> Vec<(f32, f32)> {
    let (rong, cao) = (xam.rong, xam.cao);
    let (le_x, le_y) = ((rong as f64 * LE) as usize, (cao as f64 * LE) as usize);
    let (x0, x1, y0, y1) = (le_x, rong - le_x, le_y, cao - le_y);
    if x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    let mut luoc_do = [0usize; 256];
    for y in y0..y1 {
        for &v in &xam.du_lieu[y * rong + x0..y * rong + x1] {
            luoc_do[v as usize] += 1;
        }
    }
    let tong = (x1 - x0) * (y1 - y0);
    let dich = (tong as f64 * PHAN_VI_NEN) as usize;
    let (mut cong, mut nen) = (0usize, 255i32);
    for (m, &n) in luoc_do.iter().enumerate() {
        cong += n;
        if cong > dich {
            nen = m as i32;
            break;
        }
    }
    let nguong = nen - CHENH_MUC;
    let (tam_x, tam_y) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let mut diem = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            if (xam.du_lieu[y * rong + x] as i32) < nguong {
                diem.push((x as f32 - tam_x, y as f32 - tam_y));
            }
        }
    }
    diem
}

/// Độ "nhọn" của hình chiếu theo dòng khi xoay ảnh theo kim `do_goc` độ: tổng bình phương số mực mỗi dòng.
fn diem_hinh_chieu(diem: &[(f32, f32)], rong: f64, cao: f64, do_goc: f64) -> f64 {
    let (s, c) = (do_goc.to_radians().sin() as f32, do_goc.to_radians().cos() as f32);
    let lech = ((rong + cao) / 2.0) as f32 + 2.0;
    let mut dong = vec![0u32; (rong + cao) as usize + 5];
    for &(x, y) in diem {
        // Dòng sau khi xoay theo kim đồng hồ `do_goc` (trục y hướng xuống)
        let r = (x * s + y * c + lech) as usize;
        if let Some(o) = dong.get_mut(r) {
            *o += 1;
        }
    }
    dong.iter().map(|&n| (n as f64) * (n as f64)).sum()
}

/// Dữ liệu mẫu cho test: PDF thật gồm các dòng chữ dày, có thể nghiêng / đặt `/Rotate`.
#[cfg(test)]
pub(crate) mod mau {
    use std::path::Path;

    const CAU: &str = "Cong hoa xa hoi chu nghia Viet Nam doc lap tu do hanh phuc van ban luu tru so hoa";

    /// Nội dung 1 trang: nhiều dòng chữ Helvetica 12 pt phủ trang, cả khối xoay ngược chiều kim `goc_do` độ quanh tâm trang.
    pub fn noi_dung_chu(goc_do: f64) -> String {
        let (s, c) = (goc_do.to_radians().sin(), goc_do.to_radians().cos());
        let mut nd = format!("q {c:.6} {s:.6} {:.6} {c:.6} 297.5 421 cm\n", -s);
        for i in 0..44 {
            nd += &format!("BT /F1 12 Tf -230 {} Td ({CAU} {}) Tj ET\n", 350 - i * 16, i + 1);
        }
        nd + "Q\n"
    }

    /// Ghi PDF A4 nhiều trang; `trang[i] = (nội dung luồng, /Rotate)`. Cuối file có dấu riêng cho mỗi lần ghi.
    pub fn ghi_pdf(duong_dan: &Path, trang: &[(String, i32)]) {
        let mut obj: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into(), String::new(), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into()];
        let mut kids = Vec::new();
        for (nd, xoay) in trang {
            obj.push(format!("<< /Length {} >>\nstream\n{nd}\nendstream", nd.len()));
            let so_nd = obj.len();
            obj.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Rotate {xoay} /Resources << /Font << /F1 3 0 R >> >> /Contents {so_nd} 0 R >>"));
            kids.push(format!("{} 0 R", obj.len()));
        }
        obj[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), trang.len());
        let mut ra = b"%PDF-1.4\n".to_vec();
        let mut vi_tri = Vec::new();
        for (i, o) in obj.iter().enumerate() {
            vi_tri.push(ra.len());
            ra.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = ra.len();
        ra.extend(format!("xref\n0 {}\n0000000000 65535 f \n", obj.len() + 1).bytes());
        for v in vi_tri {
            ra.extend(format!("{v:010} 00000 n \n").bytes());
        }
        ra.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", obj.len() + 1).bytes());
        static DEM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        ra.extend(format!("% dema4-quet {:010}-{:012}\n", std::process::id(), DEM.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).bytes());
        std::fs::write(duong_dan, ra).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::pdf::render::render_rgb;

    /// Đo trang PDF có khối chữ xoay ngược kim `goc_do` độ (cần chỉnh theo kim `goc_do` độ).
    fn do_pdf(goc_do: f64) -> i16 {
        let d = std::env::temp_dir().join(format!("dema4_nghieng_{}_{}", std::process::id(), (goc_do * 100.0) as i64));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.pdf");
        mau::ghi_pdf(&p, &[(mau::noi_dung_chu(goc_do), 0)]);
        let doc = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        let kq = do_nghieng_trang(&doc.load_page(0).unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        kq
    }

    #[test]
    fn do_dung_goc_tong_hop() {
        for g in [0.5, 1.5, 3.0, 5.0, -0.5, -1.5, -3.0, -5.0] {
            let kq = do_pdf(g);
            let sai = (kq as f64 / 10.0 - g).abs();
            assert!(sai <= 0.2, "góc {g}° đo ra {}° (sai {sai})", kq as f64 / 10.0);
        }
    }

    #[test]
    fn trang_thang_hoac_nghieng_nho_khong_chinh() {
        assert_eq!(do_pdf(0.0), 0);
        assert_eq!(do_pdf(0.2), 0, "dưới 0,3° không chỉnh");
    }

    #[test]
    fn trang_trang_va_it_chu_khong_do() {
        let trang = Anh { rong: 800, cao: 1100, kenh: 3, du_lieu: vec![255; 800 * 1100 * 3] };
        assert_eq!(do_nghieng(&trang), 0);
        // Vài chấm đen lẻ: dưới ngưỡng mực
        let mut it = trang.clone();
        for y in 500..510 {
            for x in 300..310 {
                it.du_lieu[(y * 800 + x) * 3..(y * 800 + x) * 3 + 3].fill(0);
            }
        }
        assert_eq!(do_nghieng(&it), 0);
        assert_eq!(do_nghieng(&Anh { rong: 2, cao: 2, kenh: 3, du_lieu: vec![0; 12] }), 0, "ảnh quá nhỏ");
    }

    #[test]
    fn vien_den_trong_le_bo_khong_lam_lech() {
        let d = std::env::temp_dir().join(format!("dema4_nghieng_vien_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.pdf");
        mau::ghi_pdf(&p, &[(mau::noi_dung_chu(2.0), 0)]);
        let doc = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        let mut anh = render_rgb(&doc.load_page(0).unwrap(), 100.0).unwrap();
        // Viền đen thẳng trục dày 2,5 % mỗi cạnh (như nền máy scan lộ ra), nằm trong phần bỏ viền
        let (r, c) = (anh.rong, anh.cao);
        let (dx, dy) = ((r as f64 * 0.025) as usize, (c as f64 * 0.025) as usize);
        for y in 0..c {
            for x in 0..r {
                if x < dx || x >= r - dx || y < dy || y >= c - dy {
                    anh.du_lieu[(y * r + x) * 3..(y * r + x) * 3 + 3].fill(0);
                }
            }
        }
        let kq = do_nghieng(&anh);
        let _ = std::fs::remove_dir_all(&d);
        assert!((kq as f64 / 10.0 - 2.0).abs() <= 0.2, "đo ra {}°", kq as f64 / 10.0);
    }
}
