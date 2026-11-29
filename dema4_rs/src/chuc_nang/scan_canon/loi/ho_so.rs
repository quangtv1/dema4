//! Hồ sơ quét: bộ tham số người dùng chọn một lần, lưu dạng JSON.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::may_quet::{CauHinhQuet, Mat, Mau};

pub const DPI_HOP_LE: [u32; 5] = [150, 200, 300, 400, 600];
pub const JPEG_Q_NHO_NHAT: u8 = 50;
pub const JPEG_Q_LON_NHAT: u8 = 95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChiaFile {
    /// Mỗi lần nạp giấy ra một file PDF.
    MoiLanNap,
    /// Gộp các lần nạp tới khi bấm Lưu.
    GopToiKhiLuu,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HoSoQuet {
    pub ten: String,
    /// Mã thiết bị đã chọn; trống = chọn lúc quét.
    pub thiet_bi: String,
    pub dpi: u32,
    pub mau: Mau,
    pub mat: Mat,
    pub jpeg_q: u8,
    pub nghieng: bool,
    pub tu_kho: bool,
    pub trung_nap: bool,
    pub do_trang: bool,
    pub thu_muc_dich: String,
    pub tien_to: String,
    pub chia: ChiaFile,
    pub mo_boc_tach: bool,
}

impl HoSoQuet {
    pub fn mac_dinh() -> Self {
        Self {
            ten: "Mặc định".into(),
            thiet_bi: String::new(),
            dpi: 300,
            mau: Mau::Mau,
            mat: Mat::HaiMat,
            jpeg_q: 80,
            nghieng: true,
            tu_kho: true,
            trung_nap: true,
            do_trang: true,
            thu_muc_dich: String::new(),
            tien_to: "scan".into(),
            chia: ChiaFile::MoiLanNap,
            mo_boc_tach: false,
        }
    }

    /// Đọc từ JSON: khoá thiếu hoặc sai kiểu lấy mặc định, khoá lạ bỏ qua, giá trị ngoài khoảng được đưa về hợp lệ.
    /// Không phải JSON đối tượng → `None`.
    pub fn doc_json(s: &str) -> Option<Self> {
        let Value::Object(m) = serde_json::from_str(s).ok()? else { return None };
        let md = Self::mac_dinh();
        let mut hs = Self {
            ten: lay(&m, "ten", md.ten),
            thiet_bi: lay(&m, "thiet_bi", md.thiet_bi),
            dpi: lay(&m, "dpi", md.dpi),
            mau: lay(&m, "mau", md.mau),
            mat: lay(&m, "mat", md.mat),
            jpeg_q: lay(&m, "jpeg_q", md.jpeg_q),
            nghieng: lay(&m, "nghieng", md.nghieng),
            tu_kho: lay(&m, "tu_kho", md.tu_kho),
            trung_nap: lay(&m, "trung_nap", md.trung_nap),
            do_trang: lay(&m, "do_trang", md.do_trang),
            thu_muc_dich: lay(&m, "thu_muc_dich", md.thu_muc_dich),
            tien_to: lay(&m, "tien_to", md.tien_to),
            chia: lay(&m, "chia", md.chia),
            mo_boc_tach: lay(&m, "mo_boc_tach", md.mo_boc_tach),
        };
        hs.chuan_hoa();
        Some(hs)
    }

    pub fn ghi_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn chuan_hoa(&mut self) {
        if !DPI_HOP_LE.contains(&self.dpi) {
            self.dpi = 300;
        }
        self.jpeg_q = self.jpeg_q.clamp(JPEG_Q_NHO_NHAT, JPEG_Q_LON_NHAT);
    }

    pub fn cau_hinh_quet(&self) -> CauHinhQuet {
        CauHinhQuet { dpi: self.dpi, mau: self.mau, mat: self.mat, jpeg_q: self.jpeg_q, nghieng: self.nghieng, tu_kho: self.tu_kho, trung_nap: self.trung_nap }
    }
}

fn lay<T: DeserializeOwned>(m: &Map<String, Value>, khoa: &str, mac_dinh: T) -> T {
    m.get(khoa).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or(mac_dinh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_dinh_dung_quyet_dinh() {
        let h = HoSoQuet::mac_dinh();
        assert_eq!((h.dpi, h.mau, h.mat, h.jpeg_q), (300, Mau::Mau, Mat::HaiMat, 80));
        assert!(h.nghieng && h.tu_kho && h.trung_nap && h.do_trang);
        assert_eq!(h.chia, ChiaFile::MoiLanNap);
        assert!(!h.mo_boc_tach);
    }

    #[test]
    fn json_di_het_vong() {
        let mut h = HoSoQuet::mac_dinh();
        h.ten = "Hồ sơ \"A\"".into();
        h.dpi = 200;
        h.mau = Mau::Xam;
        h.chia = ChiaFile::GopToiKhiLuu;
        h.mo_boc_tach = true;
        h.thu_muc_dich = "/Thư mục/đích".into();
        assert_eq!(HoSoQuet::doc_json(&h.ghi_json()), Some(h));
    }

    #[test]
    fn json_cu_thieu_truong_lay_mac_dinh_khoa_la_bi_bo() {
        let h = HoSoQuet::doc_json(r#"{"ten":"Cũ","dpi":200,"khoa_la":1}"#).unwrap();
        assert_eq!(h.ten, "Cũ");
        assert_eq!(h.dpi, 200);
        assert_eq!(HoSoQuet { ten: "Mặc định".into(), ..h }, HoSoQuet { dpi: 200, ..HoSoQuet::mac_dinh() });
    }

    #[test]
    fn truong_sai_kieu_lay_mac_dinh() {
        let h = HoSoQuet::doc_json(r#"{"dpi":"cao","mau":"Tim","do_trang":3}"#).unwrap();
        assert_eq!(h, HoSoQuet::mac_dinh());
    }

    #[test]
    fn dpi_ngoai_danh_sach_ve_300() {
        for dpi in [0, 100, 299, 1200] {
            assert_eq!(HoSoQuet::doc_json(&format!(r#"{{"dpi":{dpi}}}"#)).unwrap().dpi, 300, "{dpi}");
        }
        for dpi in DPI_HOP_LE {
            assert_eq!(HoSoQuet::doc_json(&format!(r#"{{"dpi":{dpi}}}"#)).unwrap().dpi, dpi);
        }
    }

    #[test]
    fn jpeg_q_bi_kep() {
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":10}"#).unwrap().jpeg_q, 50);
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":100}"#).unwrap().jpeg_q, 95);
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":-5}"#).unwrap().jpeg_q, 80);
    }

    #[test]
    fn khong_phai_json_doi_tuong_la_none() {
        for s in ["", "abc", "[1]", "3"] {
            assert_eq!(HoSoQuet::doc_json(s), None, "{s:?}");
        }
    }

    #[test]
    fn cau_hinh_quet_lay_dung_truong() {
        let c = HoSoQuet::mac_dinh().cau_hinh_quet();
        assert_eq!((c.dpi, c.jpeg_q, c.mau, c.mat), (300, 80, Mau::Mau, Mat::HaiMat));
    }
}
