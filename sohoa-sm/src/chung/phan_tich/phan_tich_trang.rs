//! Phân tích 1 trang: render 1 lần → mã vạch, chỉ số trắng, phân bố hướng, chữ dải đầu trang, ảnh nhỏ (kết quả thô,
//! lưu cache);
//! cùng các hàm thuần suy ra từ kết quả thô + Cấu hình (đổi ngưỡng / mã index / độ tin cậy không render lại).

use super::chi_so_trang::{phan_loai, tinh_chi_so, ChiSoTrang, LoaiTrang};
use super::doc_chu::MoHinhChu;
use super::doc_ma::{doc_ma, MaDoc};
use super::hang_doi::ViecTrang;
use super::huong_trang::{can_tang_2, MoHinhHuong, PhanBoHuong};
use crate::chung::pdf::anh::Anh;
use crate::chung::pdf::cache_trang::{self, TrangCache};
use crate::chung::cau_hinh::LoaiMa;
use crate::chung::pdf::render::render_rgb;

/// Phần Cấu hình ảnh hưởng tới phân tích tự động.
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhPhanTich {
    pub quet_trang: bool,
    pub quet_ma: bool,
    pub quet_xoay: bool,
    /// Đọc chữ dải đầu trang nội dung để tìm trang Nghi cắt.
    pub quet_chu: bool,
    /// Cụm từ khoá Nghi cắt (cú pháp ở `khop_tu`); trang có một cụm bất kỳ là Nghi cắt.
    pub tu_nghi_tach: Vec<Vec<String>>,
    /// Mã index; trống = mọi mã hợp lệ của loại đã chọn là index.
    pub ma_index: String,
    /// Ngưỡng Trắng / Nghi trắng (tỷ lệ, 0.01 = 1 %).
    pub nguong_trang: f32,
    pub nguong_nghi: f32,
    pub tin_cay_xoay: f32,
    /// Loại mã index đọc khi `quet_ma` bật (Code 128 hoặc QR).
    pub loai_ma: LoaiMa,
    /// Độ phân giải render khi đọc mã / hướng (dò trắng dùng tối đa 100).
    pub dpi: f32,
}

impl Default for CauHinhPhanTich {
    fn default() -> Self {
        Self { quet_trang: true, quet_ma: true, quet_xoay: true, quet_chu: false, tu_nghi_tach: super::khop_tu::tach_cum(crate::chung::cau_hinh::TU_NGHI_TACH_MAC_DINH), ma_index: "NAMSAO-TACH".into(), nguong_trang: 0.01, nguong_nghi: 0.032, tin_cay_xoay: 0.8, loai_ma: LoaiMa::Code128, dpi: 150.0 }
    }
}

/// Mã đọc được lệch tối đa bấy nhiêu ký tự so với mã index trong Cấu hình vẫn tính là index.
pub const LECH_MA_TOI_DA: usize = 3;
/// Cạnh dài ảnh nhỏ cho lưới.
pub const CANH_ANH_NHO: usize = 165;

/// Kết quả thô của 1 trang (lưu cache; nhãn tự động tính lại từ đây).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KetQuaTrang {
    /// Loại mã đã dùng để quét (`None` = chưa quét mã). Đổi loại mã trong Cấu hình → trang được quét lại.
    pub loai_quet: Option<LoaiMa>,
    pub ma: Vec<MaDoc>,
    pub chi_so: Option<ChiSoTrang>,
    pub huong: Option<PhanBoHuong>,
    /// Chữ đọc được ở dải đầu trang, đã chuẩn hoá, mỗi dòng cách nhau `\n` (`None` = chưa đọc).
    pub chu_dau: Option<String>,
}

/// Khoảng cách sửa chuỗi (Levenshtein) theo ký tự.
pub fn lech_ky_tu(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut dong: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut moi = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            moi.push((dong[j + 1] + 1).min(moi[j] + 1).min(dong[j] + (ca != cb) as usize));
        }
        dong = moi;
    }
    dong[b.len()]
}

/// Trang có mã index theo Cấu hình: mã trống → mọi mã hợp lệ; có mã → mã hợp lệ hoặc lỗi checksum lệch ≤ 3 ký tự.
pub fn la_index(ma: &[MaDoc], ma_index: &str) -> bool {
    let ma_index = ma_index.trim();
    if ma_index.is_empty() {
        return ma.iter().any(|m| !m.loi_checksum);
    }
    ma.iter().any(|m| lech_ky_tu(&m.gia_tri, ma_index) <= LECH_MA_TOI_DA)
}

/// Trang là Nội dung theo kết quả thô + Cấu hình: không phải index, không Trắng, không Nghi trắng. Chỉ trang như
/// vậy mới chạy mô hình hướng.
pub fn la_noi_dung(kq: &KetQuaTrang, ch: &CauHinhPhanTich) -> bool {
    if ch.quet_ma && la_index(&kq.ma, &ch.ma_index) {
        return false;
    }
    let loai = match (ch.quet_trang, kq.chi_so) {
        (true, Some(cs)) => phan_loai(cs, ch.nguong_trang, ch.nguong_nghi),
        _ => LoaiTrang::NoiDung,
    };
    loai == LoaiTrang::NoiDung
}

/// Ảnh nhỏ xám cạnh dài `CANH_ANH_NHO`.
pub fn anh_nho(rgb: &Anh) -> Anh {
    let ty_le = CANH_ANH_NHO as f32 / rgb.rong.max(rgb.cao) as f32;
    let xam = rgb.sang_xam();
    if ty_le >= 1.0 { xam } else { xam.thu_nho(ty_le) }
}

/// Phân tích 1 trang. Đọc mã + hướng render ở `ch.dpi` (mặc định 150); chỉ dò trắng thì tối đa 100 dpi (nhanh ~3 lần).
/// Hướng và đọc chữ chỉ chạy cho trang nội dung (theo Cấu hình lúc phân tích); `mo_hinh = None` → bỏ hướng,
/// `mo_hinh_chu = None` → bỏ đọc chữ.
pub fn phan_tich_trang(trang: &mupdf::Page, ch: &CauHinhPhanTich, mo_hinh: Option<&mut MoHinhHuong>, mo_hinh_chu: Option<&mut MoHinhChu>) -> Result<(KetQuaTrang, Option<Anh>), String> {
    let mut kq = KetQuaTrang::default();
    if !ch.quet_trang && !ch.quet_ma && !ch.quet_xoay && !ch.quet_chu {
        return Ok((kq, None));
    }
    let dpi = if ch.quet_ma || ch.quet_xoay || ch.quet_chu { ch.dpi } else { ch.dpi.min(100.0) };
    let rgb = render_rgb(trang, dpi)?;
    if ch.quet_ma {
        let xam = rgb.sang_xam();
        kq.ma = doc_ma(&xam.du_lieu, xam.rong as u32, xam.cao as u32, ch.loai_ma);
        kq.loai_quet = Some(ch.loai_ma);
    }
    if ch.quet_trang {
        let r100 = if dpi > 100.0 { rgb.thu_nho(100.0 / dpi) } else { rgb.clone() };
        kq.chi_so = Some(tinh_chi_so(&r100));
    }
    if let (true, Some(mh)) = (ch.quet_xoay, mo_hinh) {
        if la_noi_dung(&kq, ch) {
            kq.huong = Some(mh.phan_bo(&rgb.du_lieu, rgb.rong, rgb.cao, ch.tin_cay_xoay)?);
        }
    }
    if let (true, Some(mh)) = (ch.quet_chu, mo_hinh_chu) {
        if la_noi_dung(&kq, ch) {
            kq.chu_dau = Some(mh.doc_dai_dau(&rgb.du_lieu, rgb.rong, rgb.cao)?);
        }
    }
    Ok((kq, Some(anh_nho(&rgb))))
}

/// Trang cần (chạy lại) phân tích với Cấu hình `ch`: chưa có kết quả, thiếu loại quét vừa bật, hoặc trang nội dung
/// cần tầng 2 hướng sau khi tăng độ tin cậy. `trang` theo từng file (chỉ số file, trang 1-based trong `ViecTrang`);
/// trang đã xoá khỏi lưới được bỏ qua.
pub fn viec_con_thieu<'a>(trang: impl IntoIterator<Item = &'a [TrangCache]>, ch: &CauHinhPhanTich) -> Vec<ViecTrang> {
    let mut ds = Vec::new();
    for (file, cac_trang) in trang.into_iter().enumerate() {
        for (i, t) in cac_trang.iter().enumerate() {
            if t.trang_thai & cache_trang::DA_XOA != 0 {
                continue;
            }
            let thieu = match &t.ket_qua {
                None => ch.quet_trang || ch.quet_ma || ch.quet_xoay || ch.quet_chu,
                Some(kq) => {
                    (ch.quet_ma && kq.loai_quet != Some(ch.loai_ma))
                        || (ch.quet_trang && kq.chi_so.is_none())
                        || (ch.quet_xoay && la_noi_dung(kq, ch) && kq.huong.is_none_or(|h| can_tang_2(&h, ch.tin_cay_xoay)))
                        || (ch.quet_chu && la_noi_dung(kq, ch) && kq.chu_dau.is_none())
                }
            };
            if thieu {
                ds.push(ViecTrang { file, trang: i + 1 });
            }
        }
    }
    ds
}


#[cfg(test)]
mod tests {
    use super::*;

    fn ma(g: &str, loi: bool) -> MaDoc {
        MaDoc { gia_tri: g.into(), loi_checksum: loi }
    }

    #[test]
    fn lech_ky_tu_dung() {
        assert_eq!(lech_ky_tu("NAMSAO-TACH", "NAMSAO-TACH"), 0);
        assert_eq!(lech_ky_tu("NAM5AO-T,CH", "NAMSAO-TACH"), 2);
        assert!(lech_ky_tu("Van-ban-khac", "NAMSAO-TACH") > LECH_MA_TOI_DA);
        assert_eq!(lech_ky_tu("abc", ""), 3);
    }

    #[test]
    fn index_theo_ma_cau_hinh() {
        assert!(la_index(&[ma("NAMSAO-TACH", false)], "NAMSAO-TACH"));
        assert!(la_index(&[ma("NAM5AO-T,CH", false)], "NAMSAO-TACH"));
        assert!(la_index(&[ma("NA_SAO-TACH", true)], "NAMSAO-TACH"), "mã lỗi checksum khớp gần vẫn là index");
        assert!(!la_index(&[ma("Van-ban-khac", false)], "NAMSAO-TACH"));
        assert!(la_index(&[ma("Van-ban-khac", false)], ""), "ô mã trống: mọi mã hợp lệ");
        assert!(!la_index(&[ma("fAMgAO-TACH", true)], ""), "ô mã trống: mã lỗi checksum không tính");
        assert!(!la_index(&[], "NAMSAO-TACH"));
    }

    fn ket_qua(dam: f32, ma_index: bool) -> KetQuaTrang {
        KetQuaTrang {
            chu_dau: None,
            loai_quet: Some(LoaiMa::Code128),
            ma: if ma_index { vec![ma("NAMSAO-TACH", false)] } else { vec![] },
            chi_so: Some(ChiSoTrang { dam, mau: 0.0 }),
            huong: None,
        }
    }

    #[test]
    fn noi_dung_chi_khi_khong_index_khong_trang_khong_nghi_trang() {
        let ch = CauHinhPhanTich::default();
        assert!(la_noi_dung(&ket_qua(0.2, false), &ch));
        assert!(!la_noi_dung(&ket_qua(0.2, true), &ch), "index");
        assert!(!la_noi_dung(&ket_qua(0.002, false), &ch), "trắng");
        assert!(!la_noi_dung(&ket_qua(0.02, false), &ch), "nghi trắng");
        assert!(la_noi_dung(&ket_qua(0.2, true), &CauHinhPhanTich { quet_ma: false, ..ch.clone() }), "tắt quét mã: mã bị bỏ qua");
        assert!(la_noi_dung(&ket_qua(0.002, false), &CauHinhPhanTich { quet_trang: false, ..ch }), "tắt quét trắng: mọi trang là nội dung");
    }

    /// Đổi loại mã trong Cấu hình: trang đã quét bằng loại khác thì còn thiếu (quét lại), trang đã đúng loại thì đủ.
    #[test]
    fn doi_loai_ma_thi_quet_lai_trang_da_quet_loai_cu() {
        let trang = |loai| TrangCache { ket_qua: Some(KetQuaTrang { loai_quet: loai, ..ket_qua(0.2, false) }), ..Default::default() };
        let ds = [vec![trang(Some(LoaiMa::Code128)), trang(Some(LoaiMa::Qr)), TrangCache::default()]];
        let moi = |ch: &CauHinhPhanTich| viec_con_thieu(ds.iter().map(Vec::as_slice), ch);
        let viec = |trang| ViecTrang { file: 0, trang };
        let code128 = CauHinhPhanTich { quet_xoay: false, ..Default::default() };
        let qr = CauHinhPhanTich { loai_ma: LoaiMa::Qr, quet_xoay: false, ..Default::default() };
        assert_eq!(moi(&code128), vec![viec(2), viec(3)], "Code 128: trang 2 là QR cũ → quét lại");
        assert_eq!(moi(&qr), vec![viec(1), viec(3)], "QR: trang 1 là Code 128 cũ → quét lại; trang 2 đã đúng loại");
    }

    #[test]
    fn viec_con_thieu_theo_loai_quet_da_co_va_trang_da_xoa() {
        let trang = |kq: Option<KetQuaTrang>, trang_thai: u8| TrangCache { ket_qua: kq, trang_thai, ..Default::default() };
        let tat_ca = CauHinhPhanTich::default();
        let ds = vec![
            vec![trang(None, 0), trang(Some(ket_qua(0.2, false)), 0), trang(None, cache_trang::DA_XOA)],
            vec![trang(Some(KetQuaTrang { loai_quet: None, ..ket_qua(0.002, false) }), 0)],
        ];
        let moi = |v: &[Vec<TrangCache>], ch: &CauHinhPhanTich| viec_con_thieu(v.iter().map(Vec::as_slice), ch);
        let viec = |file, trang| ViecTrang { file, trang };
        // Trang 2 là nội dung nhưng chưa có hướng → thiếu hướng; trang đã xoá bị bỏ
        assert_eq!(moi(&ds, &tat_ca), vec![viec(0, 1), viec(0, 2), viec(1, 1)]);
        // Chỉ bật quét trắng: trang đã có chỉ số thì đủ, chỉ trang chưa có kết quả còn thiếu
        let chi_trang = CauHinhPhanTich { quet_ma: false, quet_xoay: false, ..tat_ca.clone() };
        assert_eq!(moi(&ds, &chi_trang), vec![viec(0, 1)]);
        let khong_quet = CauHinhPhanTich { quet_trang: false, quet_ma: false, quet_xoay: false, ..tat_ca };
        assert!(moi(&ds, &khong_quet).is_empty());
    }
}

#[cfg(test)]
mod do_thoi_gian {
    use super::*;
    use std::time::Instant;

    /// Đo từng công đoạn trên 40 trang đầu 1 hồ sơ mẫu 2 (1 luồng).
    #[test]
    #[ignore = "đo tay, cần DEMA4_MAU2"]
    fn do_tung_cong_doan() {
        let p = std::path::PathBuf::from(std::env::var_os("DEMA4_MAU2").unwrap()).join("HOP 461/4762/4762.pdf");
        let doc = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        let mut mh = MoHinhHuong::nap().unwrap();
        let mut t = [0f64; 8];
        let ten = ["render 150 RGB", "sang xám", "đọc mã", "thu 100 dpi", "chỉ số trắng", "chuẩn bị tensor", "mô hình (2 tầng)", "ảnh nhỏ"];
        let n = 40;
        for i in 0..n {
            let trang = doc.load_page(i).unwrap();
            let mut moc = Instant::now();
            let mut bam = |k: usize, moc: &mut Instant| { t[k] += moc.elapsed().as_secs_f64(); *moc = Instant::now(); };
            let rgb = render_rgb(&trang, 150.0).unwrap(); bam(0, &mut moc);
            let xam = rgb.sang_xam(); bam(1, &mut moc);
            let _ = doc_ma(&xam.du_lieu, xam.rong as u32, xam.cao as u32, LoaiMa::Code128); bam(2, &mut moc);
            let r100 = rgb.thu_nho(100.0 / 150.0); bam(3, &mut moc);
            let _ = tinh_chi_so(&r100); bam(4, &mut moc);
            let _ = crate::chung::phan_tich::huong_trang::chuan_bi_dau_vao(&rgb.du_lieu, rgb.rong, rgb.cao); bam(5, &mut moc);
            let _ = mh.phan_bo(&rgb.du_lieu, rgb.rong, rgb.cao, 0.8).unwrap(); bam(6, &mut moc);
            let _ = anh_nho(&rgb); bam(7, &mut moc);
        }
        for (k, ten) in ten.iter().enumerate() {
            println!("{ten:18} {:6.1} ms/trang", t[k] * 1e3 / n as f64);
        }
        println!("{:18} {:6.1} ms/trang", "tổng", t.iter().sum::<f64>() * 1e3 / n as f64);
    }
}
