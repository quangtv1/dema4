//! Gói mô hình đọc chữ tải về (không nhúng trong exe): `<thư mục dữ liệu>/mo_hinh/chu/<mã gói>/` gồm `mo_ta.json`,
//! file ONNX đọc chữ và từ điển. `mo_ta.json` ghi cỡ + SHA-256 từng file và thông số đưa ảnh vào mô hình
//! (`ThongSoDoc`), nên đổi / cập nhật mô hình cùng họ PaddleOCR CTC không cần build lại app.
//!
//! Nạp gói luôn kiểm cỡ + SHA-256 rồi đọc thử dòng mẫu (`MoHinhChu::nap_tu`); gói hỏng / thiếu → lỗi rõ ràng, nơi gọi
//! quay về mô hình nhúng (`nap_theo_ma`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::doc_chu::{MoHinhChu, ThongSoDoc};

/// Gói tiếng Việt dùng cho PDF 2 lớp và lớp chữ ở hộp Xem lớn (PP-OCRv5 mobile tiếng Việt, dekthedev, Apache-2.0).
pub const GOI_PDF_2_LOP: &str = "vi-v5-mobile-dekthedev";
/// Tên file mô tả trong thư mục gói.
pub const FILE_MO_TA: &str = "mo_ta.json";

/// 1 file của gói: tên phẳng (không thư mục con), cỡ byte và SHA-256 (hex thường).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileGoi {
    pub file: String,
    pub co: u64,
    pub sha256: String,
}

/// Nội dung `mo_ta.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoTaGoi {
    /// Mã gói = tên thư mục (chữ thường, số, `-`).
    pub ma: String,
    pub ten: String,
    pub phien_ban: u32,
    pub giay_phep: String,
    pub nguon: String,
    /// Mô hình đọc chữ (ONNX).
    pub doc: FileGoi,
    /// Từ điển: mỗi dòng 1 ký tự, theo thứ tự lớp 1..n của đầu ra.
    pub tu_dien: FileGoi,
    pub thong_so: ThongSoDoc,
}

impl MoTaGoi {
    /// Kiểm mã gói và tên file: chỉ ký tự an toàn, không đường dẫn (gói nhập tay không ghi được ra ngoài thư mục gói).
    pub fn kiem(&self) -> Result<(), String> {
        let an_toan = |s: &str, them: &[char]| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || them.contains(&c)) && !s.starts_with('.');
        if !an_toan(&self.ma, &[]) {
            return Err(format!("mã gói không hợp lệ: \"{}\"", self.ma));
        }
        for f in [&self.doc, &self.tu_dien] {
            if !an_toan(&f.file, &['.', '_']) {
                return Err(format!("tên file trong gói không hợp lệ: \"{}\"", f.file));
            }
            if f.sha256.len() != 64 || !f.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("mã SHA-256 của {} không hợp lệ", f.file));
            }
        }
        Ok(())
    }
}

/// `<thư mục dữ liệu>/mo_hinh/chu`.
pub fn thu_muc_goc() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join("mo_hinh").join("chu")
}

/// Đọc + kiểm `mo_ta.json` của thư mục gói.
pub fn doc_mo_ta(thu_muc: &Path) -> Result<MoTaGoi, String> {
    let s = std::fs::read_to_string(thu_muc.join(FILE_MO_TA)).map_err(|e| format!("không đọc được {FILE_MO_TA}: {e}"))?;
    let mt: MoTaGoi = serde_json::from_str(&s).map_err(|e| format!("{FILE_MO_TA} sai cấu trúc: {e}"))?;
    mt.kiem()?;
    if thu_muc.file_name().and_then(|t| t.to_str()) != Some(mt.ma.as_str()) {
        return Err(format!("thư mục gói không trùng mã gói \"{}\"", mt.ma));
    }
    Ok(mt)
}

/// Các gói có `mo_ta.json` đọc được trong `goc`, theo mã (chưa kiểm SHA / chưa thử mô hình).
pub fn liet_ke_trong(goc: &Path) -> Vec<MoTaGoi> {
    let mut ds: Vec<MoTaGoi> = std::fs::read_dir(goc).into_iter().flatten().flatten().filter(|m| m.path().is_dir()).filter_map(|m| doc_mo_ta(&m.path()).ok()).collect();
    ds.sort_by(|a, b| a.ma.cmp(&b.ma));
    ds
}

/// Các gói đã cài.
#[allow(dead_code)] // giao diện chọn gói (Cấu hình Tách) dùng
pub fn liet_ke() -> Vec<MoTaGoi> {
    liet_ke_trong(&thu_muc_goc())
}

/// Gói `ma` đã có trong `goc` với đủ file đúng cỡ (SHA kiểm lúc nạp).
pub fn co_goi_trong(goc: &Path, ma: &str) -> bool {
    let tm = goc.join(ma);
    doc_mo_ta(&tm).is_ok_and(|mt| [&mt.doc, &mt.tu_dien].iter().all(|f| std::fs::metadata(tm.join(&f.file)).is_ok_and(|m| m.is_file() && m.len() == f.co)))
}

/// Gói `ma` đã cài.
pub fn co_goi(ma: &str) -> bool {
    co_goi_trong(&thu_muc_goc(), ma)
}

/// Đọc 1 file của gói, kiểm cỡ + SHA-256.
fn doc_file(thu_muc: &Path, f: &FileGoi) -> Result<Vec<u8>, String> {
    let b = std::fs::read(thu_muc.join(&f.file)).map_err(|e| format!("không đọc được {}: {e}", f.file))?;
    if b.len() as u64 != f.co {
        return Err(format!("{} sai kích thước ({} / {} byte)", f.file, b.len(), f.co));
    }
    let sha: String = Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect();
    if !sha.eq_ignore_ascii_case(&f.sha256) {
        return Err(format!("{} sai mã kiểm SHA-256", f.file));
    }
    Ok(b)
}

/// Nạp gói `ma` trong `goc`: kiểm file, rồi `MoHinhChu::nap_tu` (khớp số lớp + đọc thử dòng mẫu).
pub fn nap_goi_trong(goc: &Path, ma: &str) -> Result<MoHinhChu, String> {
    let tm = goc.join(ma);
    let mt = doc_mo_ta(&tm)?;
    let doc = doc_file(&tm, &mt.doc)?;
    let tu_dien = String::from_utf8(doc_file(&tm, &mt.tu_dien)?).map_err(|_| "từ điển không phải UTF-8".to_string())?;
    MoHinhChu::nap_tu(&doc, &tu_dien, mt.thong_so).map_err(|e| format!("gói {ma}: {e}"))
}

/// Nạp gói `ma` đã cài.
pub fn nap_goi(ma: &str) -> Result<MoHinhChu, String> {
    nap_goi_trong(&thu_muc_goc(), ma)
}

/// Nạp theo cấu hình: `ma` trống = mô hình nhúng; gói lỗi → mô hình nhúng + cảnh báo (để báo người dùng, không im lặng).
pub fn nap_theo_ma(ma: &str) -> Result<(MoHinhChu, Option<String>), String> {
    if ma.is_empty() {
        return MoHinhChu::nap().map(|m| (m, None));
    }
    match nap_goi(ma) {
        Ok(m) => Ok((m, None)),
        Err(e) => MoHinhChu::nap().map(|m| (m, Some(format!("Không dùng được mô hình đọc chữ \"{ma}\" ({e}) — dùng mô hình có sẵn")))),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    static DOC_NHUNG: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_doc_v6_tiny.onnx"));
    static TU_DIEN_NHUNG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_tu_dien_v6.txt"));

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
    }

    /// Tạo gói `ma` trong `goc` từ mô hình nhúng (để thử nạp gói không cần mạng).
    pub(crate) fn tao_goi(goc: &Path, ma: &str, doc: &[u8], tu_dien: &str, ts: ThongSoDoc) -> MoTaGoi {
        let tm = goc.join(ma);
        std::fs::create_dir_all(&tm).unwrap();
        std::fs::write(tm.join("doc.onnx"), doc).unwrap();
        std::fs::write(tm.join("tu_dien.txt"), tu_dien).unwrap();
        let mt = MoTaGoi {
            ma: ma.into(),
            ten: "Thử".into(),
            phien_ban: 1,
            giay_phep: "Apache-2.0".into(),
            nguon: "thu".into(),
            doc: FileGoi { file: "doc.onnx".into(), co: doc.len() as u64, sha256: sha(doc) },
            tu_dien: FileGoi { file: "tu_dien.txt".into(), co: tu_dien.len() as u64, sha256: sha(tu_dien.as_bytes()) },
            thong_so: ts,
        };
        std::fs::write(tm.join(FILE_MO_TA), serde_json::to_string_pretty(&mt).unwrap()).unwrap();
        mt
    }

    fn thu_muc(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_goi_chu_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn nap_goi_dung_va_liet_ke() {
        let goc = thu_muc("dung");
        tao_goi(&goc, "tiny-thu", DOC_NHUNG, TU_DIEN_NHUNG, ThongSoDoc::NHUNG);
        assert!(co_goi_trong(&goc, "tiny-thu") && !co_goi_trong(&goc, "khong-co"));
        assert_eq!(liet_ke_trong(&goc).iter().map(|m| m.ma.as_str()).collect::<Vec<_>>(), ["tiny-thu"]);
        nap_goi_trong(&goc, "tiny-thu").unwrap();
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn tu_choi_sai_sha_sai_co_va_mo_ta_hong() {
        let goc = thu_muc("sai");
        tao_goi(&goc, "a", DOC_NHUNG, TU_DIEN_NHUNG, ThongSoDoc::NHUNG);
        // Sửa 1 byte từ điển, giữ cỡ → sai SHA
        let p = goc.join("a").join("tu_dien.txt");
        let mut b = std::fs::read(&p).unwrap();
        b[0] ^= 1;
        std::fs::write(&p, &b).unwrap();
        assert!(nap_goi_trong(&goc, "a").err().unwrap().contains("SHA-256"));
        // Cắt bớt mô hình → sai cỡ, cũng không còn "đã có"
        let p = goc.join("a").join("doc.onnx");
        std::fs::write(&p, &DOC_NHUNG[..100]).unwrap();
        assert!(nap_goi_trong(&goc, "a").err().unwrap().contains("kích thước"));
        assert!(!co_goi_trong(&goc, "a"));
        // Mô tả hỏng / mã không trùng thư mục / tên file có đường dẫn
        std::fs::write(goc.join("a").join(FILE_MO_TA), "{").unwrap();
        assert!(nap_goi_trong(&goc, "a").err().unwrap().contains("sai cấu trúc"));
        let mut mt = tao_goi(&goc, "b", DOC_NHUNG, TU_DIEN_NHUNG, ThongSoDoc::NHUNG);
        mt.ma = "c".into();
        std::fs::write(goc.join("b").join(FILE_MO_TA), serde_json::to_string(&mt).unwrap()).unwrap();
        assert!(nap_goi_trong(&goc, "b").err().unwrap().contains("không trùng"));
        mt.ma = "b".into();
        mt.doc.file = "../doc.onnx".into();
        assert!(mt.kiem().is_err());
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn tu_choi_goi_doc_sai_dong_mau() {
        let goc = thu_muc("doc_sai");
        let xao: String = TU_DIEN_NHUNG.lines().rev().collect::<Vec<_>>().join("\n");
        tao_goi(&goc, "xao", DOC_NHUNG, &xao, ThongSoDoc::NHUNG);
        assert!(nap_goi_trong(&goc, "xao").err().unwrap().contains("dòng mẫu"));
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn nap_theo_ma_trong_dung_mo_hinh_nhung() {
        let (_, cb) = nap_theo_ma("").unwrap();
        assert!(cb.is_none());
        let (_, cb) = nap_theo_ma("goi-khong-ton-tai-xyz").unwrap();
        assert!(cb.unwrap().contains("dùng mô hình có sẵn"));
    }
    /// Gói tiếng Việt thật: `DEMA4_MO_HINH_VI` = thư mục có `ppocrv5_vi_rec.onnx` + `vi_dict.txt` (dekthedev).
    #[test]
    #[ignore = "cần DEMA4_MO_HINH_VI"]
    fn goi_tieng_viet_that_nap_va_doc_dau() {
        let d = PathBuf::from(std::env::var_os("DEMA4_MO_HINH_VI").expect("đặt DEMA4_MO_HINH_VI"));
        let doc = std::fs::read(d.join("ppocrv5_vi_rec.onnx")).unwrap();
        let tu_dien = std::fs::read_to_string(d.join("vi_dict.txt")).unwrap();
        let goc = thu_muc("vi");
        tao_goi(&goc, GOI_PDF_2_LOP, &doc, &tu_dien, ThongSoDoc { bgr: true, cao: 48, rong_toi_da: 1280, dau_cach_cuoi: true });
        nap_goi_trong(&goc, GOI_PDF_2_LOP).unwrap();
        // Bỏ lớp dấu cách cuối → số lớp lệch từ điển → từ chối
        tao_goi(&goc, "vi-thieu-cach", &doc, &tu_dien, ThongSoDoc { bgr: true, cao: 48, rong_toi_da: 1280, dau_cach_cuoi: false });
        assert!(nap_goi_trong(&goc, "vi-thieu-cach").err().unwrap().contains("lớp"));
        let _ = std::fs::remove_dir_all(&goc);
    }
}

