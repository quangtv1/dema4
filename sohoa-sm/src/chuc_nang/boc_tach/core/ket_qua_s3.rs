//! Đẩy kết quả bóc tách (Excel + JSONL) lên `<tiền tố nguồn>/ket_qua/` trong bucket của nguồn Kho S3 / Google Cloud
//! Storage. Kết quả trên máy luôn ghi trước; tải lên lỗi chỉ để lại cờ "chưa đồng bộ" cạnh dữ liệu của thư mục nguồn
//! để lần sau (mở lại, lưu tiếp) tải bù. Tên đối tượng kèm mã máy nên máy này không ghi đè kết quả của máy khác.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::nguon_s3::THU_MUC_KET_QUA;
use crate::chung::luu_tru_s3::luu_tru::{chuan_hoa_tien_to, DichMay};
use crate::chung::luu_tru_s3::s3::{KhachS3, LoiS3, SO_LAN_TOI_DA};

pub const LOAI_XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const LOAI_JSONL: &str = "application/x-ndjson";

/// Một file kết quả trên máy kèm tên đối tượng và kiểu nội dung khi đẩy lên.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TepKetQua {
    pub tep: PathBuf,
    pub ten: String,
    pub loai_noi_dung: &'static str,
}

/// `<tên>__<mã máy>.<đuôi>`: ký tự không dùng được trong tên đối tượng (`/`, `\`, điều khiển) → `_`.
pub fn ten_doi_tuong(ten: &str, ma_may: &str, duoi: &str) -> String {
    let sach = |s: &str| -> String { s.trim().chars().map(|c| if c.is_control() || matches!(c, '/' | '\\') { '_' } else { c }).collect() };
    let ten = sach(ten);
    let ten = if ten.trim_matches('.').is_empty() { "boc_tach".to_string() } else { ten };
    format!("{ten}__{}.{duoi}", sach(ma_may))
}

/// Các file kết quả có trên máy: JSONL (kho kết quả của máy này) và Excel của loại tài liệu `ten_loai`.
pub fn tep_can_len(jsonl: &Path, excel: &Path, ten_loai: &str, ma_may: &str) -> Vec<TepKetQua> {
    let mut v = Vec::new();
    if excel.is_file() {
        v.push(TepKetQua { tep: excel.to_path_buf(), ten: ten_doi_tuong(ten_loai, ma_may, "xlsx"), loai_noi_dung: LOAI_XLSX });
    }
    if jsonl.is_file() {
        v.push(TepKetQua { tep: jsonl.to_path_buf(), ten: ten_doi_tuong("boc_tach", ma_may, "jsonl"), loai_noi_dung: LOAI_JSONL });
    }
    v
}

/// Đích của kết quả: cùng bucket, tiền tố = tiền tố nguồn + `ket_qua`.
pub fn dich_ket_qua(d: &DichMay) -> DichMay {
    DichMay { tien_to: format!("{}{THU_MUC_KET_QUA}", chuan_hoa_tien_to(&d.tien_to)), ..d.clone() }
}

/// Đẩy lần lượt `tep` lên bằng `khach` (đã dựng với `dich_ket_qua`); mỗi file thử lại lỗi tạm thời. Dừng ở lỗi đầu tiên.
pub fn day_len(khach: &KhachS3, tep: &[TepKetQua], nghi: Duration) -> Result<usize, LoiS3> {
    for t in tep {
        khach.tai_tep_ten(&t.tep, &t.ten, t.loai_noi_dung, SO_LAN_TOI_DA, nghi)?;
    }
    Ok(tep.len())
}

fn file_co(thu_muc_nguon: &Path) -> PathBuf {
    crate::chung::du_lieu_an::thu_muc_an(thu_muc_nguon).join("len_bucket.cho")
}

/// Còn kết quả chưa lên bucket (lần tải trước lỗi hoặc có thay đổi chưa kịp tải).
pub fn co_cho(thu_muc_nguon: &Path) -> bool {
    file_co(thu_muc_nguon).exists()
}

pub fn dat_co_cho(thu_muc_nguon: &Path) {
    let f = file_co(thu_muc_nguon);
    if let Some(cha) = f.parent() {
        let _ = std::fs::create_dir_all(cha);
    }
    let _ = std::fs::write(f, b"1");
}

pub fn xoa_co_cho(thu_muc_nguon: &Path) {
    let _ = std::fs::remove_file(file_co(thu_muc_nguon));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use zeroize::Zeroizing;

    use super::*;
    use crate::chung::luu_tru_s3::luu_tru::{KhoaTruyCap, LoaiLuuTru};
    use crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia;

    fn khach(m: &MayChuGia) -> KhachS3 {
        let d = DichMay { endpoint: m.dia_chi(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "quet/2026".into() };
        KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &dich_ket_qua(&d), &KhoaTruyCap { access: "AKIAEXAMPLE".into(), bi_mat: Zeroizing::new("SECRET-KHONG-DUOC-LO".into()) }, false).unwrap()
    }

    fn thu_muc_thu(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_kq_s3_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ten_doi_tuong_kem_ma_may_va_bo_ky_tu_cam() {
        assert_eq!(ten_doi_tuong("Văn bản hành chính", "SM-1A2B-3C4D-5E6F", "xlsx"), "Văn bản hành chính__SM-1A2B-3C4D-5E6F.xlsx");
        assert_eq!(ten_doi_tuong("Hợp đồng/2026\\a", "SM-X", "jsonl"), "Hợp đồng_2026_a__SM-X.jsonl");
        assert_eq!(ten_doi_tuong("  ", "SM-X", "xlsx"), "boc_tach__SM-X.xlsx");
        assert_ne!(ten_doi_tuong("a", "SM-MAY-1", "xlsx"), ten_doi_tuong("a", "SM-MAY-2", "xlsx"), "hai máy không ghi đè nhau");
    }

    #[test]
    fn dich_ket_qua_la_thu_muc_ket_qua_duoi_tien_to_nguon() {
        let d = DichMay { endpoint: "http://x:9000".into(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "/quet//2026/".into() };
        assert_eq!(dich_ket_qua(&d).tien_to, "quet/2026/ket_qua");
        assert_eq!(dich_ket_qua(&DichMay { tien_to: String::new(), ..d }).tien_to, "ket_qua");
    }

    #[test]
    fn tep_can_len_chi_lay_file_co_that() {
        let d = thu_muc_thu("tep");
        let (x, j) = (d.join("a.xlsx"), d.join("b.jsonl"));
        assert!(tep_can_len(&j, &x, "Loại", "SM-X").is_empty());
        std::fs::write(&j, "{}").unwrap();
        assert_eq!(tep_can_len(&j, &x, "Loại", "SM-X").iter().map(|t| t.ten.as_str()).collect::<Vec<_>>(), ["boc_tach__SM-X.jsonl"]);
        std::fs::write(&x, "x").unwrap();
        assert_eq!(tep_can_len(&j, &x, "Loại", "SM-X").len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn day_len_gui_dung_khoa_doi_tuong_noi_dung_va_kieu() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let d = thu_muc_thu("day");
        let (x, j) = (d.join("a.xlsx"), d.join("b.jsonl"));
        std::fs::write(&x, b"XLSX-NOI-DUNG").unwrap();
        std::fs::write(&j, b"{\"file\":\"a.pdf\"}\n").unwrap();
        let tep = tep_can_len(&j, &x, "Văn bản", "SM-AAAA-BBBB-CCCC");
        assert_eq!(day_len(&khach(&m), &tep, Duration::from_millis(1)), Ok(2));
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g.len(), 2);
        assert!(g.iter().all(|y| y.phuong_thuc == "PUT"));
        // Tên có dấu cách / chữ Việt được mã hoá phần trăm trong đường dẫn
        assert!(g[0].duong_dan.starts_with("/kho/quet/2026/ket_qua/V%C4%83n%20b%E1%BA%A3n__SM-AAAA-BBBB-CCCC.xlsx"), "{}", g[0].duong_dan);
        assert_eq!(g[0].than, b"XLSX-NOI-DUNG");
        assert_eq!(g[0].dau("content-type"), Some(LOAI_XLSX));
        assert_eq!(g[1].duong_dan, "/kho/quet/2026/ket_qua/boc_tach__SM-AAAA-BBBB-CCCC.jsonl");
        assert_eq!(g[1].dau("content-type"), Some(LOAI_JSONL));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn day_len_loi_may_chu_tra_loi_va_khong_im_lang() {
        let m = MayChuGia::chay(Arc::new(|_, _| (503, String::new())));
        let d = thu_muc_thu("loi");
        let j = d.join("b.jsonl");
        std::fs::write(&j, "{}").unwrap();
        let tep = tep_can_len(&j, &d.join("khong_co.xlsx"), "L", "SM-X");
        assert_eq!(day_len(&khach(&m), &tep, Duration::from_millis(1)), Err(LoiS3::MayChu(503)));
        assert_eq!(m.so_yeu_cau(), SO_LAN_TOI_DA as usize);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn co_cho_dat_va_xoa() {
        let d = thu_muc_thu("co");
        assert!(!co_cho(&d));
        dat_co_cho(&d);
        assert!(co_cho(&d));
        xoa_co_cho(&d);
        assert!(!co_cho(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
