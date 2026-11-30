//! Lõi Ký số, không dùng egui. Mỗi module con chứa một nhóm việc; phần phụ thuộc hệ điều hành đặt sau `cfg`.

pub(crate) mod bao_cao;
pub(crate) mod bo_tri;
pub(crate) mod cau_hinh;
pub(crate) mod hang_so;
pub(crate) mod ky;
pub(crate) mod kiem_tra;
pub(crate) mod lo;
pub(crate) mod loi_ky;
pub(crate) mod mat_ma;
pub(crate) mod nguon_khoa;
pub(crate) mod pdf;
pub(crate) mod pin;

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Khung biên dịch được và năm chứng thư CA nhúng sẵn có mặt, đúng định dạng PEM.
    #[test]
    fn khung_bien_dich() {
        let thu_muc = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ky_so/ca");
        for ten in ["rootca.crt", "cp.crt", "rootcag2.crt", "dcscag2.crt", "cpg2.crt"] {
            let noi_dung = std::fs::read_to_string(thu_muc.join(ten)).unwrap();
            assert!(noi_dung.starts_with("-----BEGIN CERTIFICATE-----"), "{ten} không phải PEM");
        }
    }
}
