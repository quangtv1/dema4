//! File mô hình nhận diện layout (YOLOv12s-DocLayNet, AGPL-3.0) — không nhúng trong exe:
//! tải 1 lần từ kho XoaGhim công khai (hoặc chọn file có sẵn), kiểm kích thước + SHA-256, lưu vào
//! `<thư mục dữ liệu>/mo_hinh/`; sau đó dùng ngoại tuyến. Phần tải / kiểm dùng chung ở `chung::tai_mo_hinh`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub use crate::chung::tai_mo_hinh::{TaiMoHinh, TrangThaiMoHinh};
use crate::chung::tai_mo_hinh::{nhap_kiem, tai_kiem};

pub const TEN_FILE: &str = "yolov12s-doclaynet.onnx";
pub const CO_FILE: u64 = 37_544_909;
pub const SHA256: &str = "b5c0defaf2748d3a02438311be854a12a4b47698633ba7f91a08567197fe927a";
/// Bản công khai trong kho XoaGhim (cùng file, cùng SHA-256) — tải thẳng, không cần bản phát hành riêng.
pub const DIA_CHI: &str = "https://raw.githubusercontent.com/quangtv1/xoaghim/main/resources/models/yolov12s-doclaynet.onnx";

/// `<thư mục dữ liệu>/mo_hinh/yolov12s-doclaynet.onnx`.
pub fn duong_dan() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join("mo_hinh").join(TEN_FILE)
}

/// Đã có file mô hình đúng kích thước (SHA chỉ kiểm lúc tải / chọn file cho nhanh).
pub fn co_san() -> bool {
    std::fs::metadata(duong_dan()).is_ok_and(|m| m.is_file() && m.len() == CO_FILE)
}

/// Tải `url` về `dich` (đúng mô hình của app). `tien_do(đã tải, tổng)` gọi sau mỗi đoạn; `dung` = huỷ.
#[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
pub fn tai(url: &str, dich: &Path, tien_do: impl Fn(u64, u64), dung: &AtomicBool) -> Result<(), String> {
    tai_kiem(url, dich, CO_FILE, SHA256, &tien_do, dung)
}

/// Chép file mô hình người dùng chọn vào chỗ (kiểm kích thước + SHA-256 trước).
#[allow(dead_code)] // chưa dùng
pub fn nhap_file(p: &Path) -> Result<(), String> {
    nhap_kiem(p, &duong_dan(), CO_FILE, SHA256, &AtomicBool::new(false))
}

/// Trạng thái lúc mở app / chưa có việc nền: có file đúng cỡ = sẵn sàng.
pub fn trang_thai_hien_tai() -> TrangThaiMoHinh {
    TrangThaiMoHinh::theo(co_san())
}

/// Tải mô hình từ kho XoaGhim công khai về `duong_dan()` (luồng nền).
pub fn tai_nen(bao_doi: impl Fn() + Send + 'static) -> TaiMoHinh {
    TaiMoHinh::tai_tu(DIA_CHI.to_string(), duong_dan(), CO_FILE, SHA256.to_string(), bao_doi)
}

/// Kiểm rồi chép file người dùng chọn vào `duong_dan()` (luồng nền).
pub fn nhap_nen(nguon: PathBuf, bao_doi: impl Fn() + Send + 'static) -> TaiMoHinh {
    TaiMoHinh::nhap_tu(nguon, duong_dan(), CO_FILE, SHA256.to_string(), bao_doi)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tải thật từ `DIA_CHI` (cần mạng): đúng cỡ + SHA-256, ghi xong mới đổi tên. Chạy:
    /// `cargo test --release -- --ignored tai_that_tu_dia_chi`
    #[test]
    #[ignore = "cần mạng"]
    fn tai_that_tu_dia_chi() {
        let d = std::env::temp_dir().join(format!("dema4_tai_mo_hinh_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let dich = d.join(TEN_FILE);
        tai(DIA_CHI, &dich, |_, _| {}, &AtomicBool::new(false)).expect("tải mô hình");
        assert_eq!(std::fs::metadata(&dich).unwrap().len(), CO_FILE);
        let _ = std::fs::remove_dir_all(&d);
    }
}
