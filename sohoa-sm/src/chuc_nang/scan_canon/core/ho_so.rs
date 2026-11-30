//! Hồ sơ quét: bộ tham số người dùng chọn một lần, lưu dạng JSON.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::may_quet::{CauHinhQuet, KhoGiay, Mat, Mau};

pub const DPI_HOP_LE: [u32; 5] = [150, 200, 300, 400, 600];
pub const JPEG_Q_NHO_NHAT: u8 = 50;
pub const JPEG_Q_LON_NHAT: u8 = 100;
/// Chất lượng JPEG mặc định của hồ sơ mới.
pub const JPEG_Q_MAC_DINH: u8 = 100;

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
    /// Khổ giấy: tự động phát hiện (mặc định), A4 hoặc A3.
    pub kho_giay: KhoGiay,
    pub thu_muc_dich: String,
    pub tien_to: String,
    pub chia: ChiaFile,
    pub mo_boc_tach: bool,
}

/// Thư mục lưu mặc định: Desktop của người dùng (Windows `%USERPROFILE%\\Desktop`, macOS `~/Desktop`).
/// Không đọc được biến môi trường → rỗng (người dùng tự chọn).
pub fn thu_muc_desktop() -> String {
    let nha = if cfg!(windows) { std::env::var_os("USERPROFILE") } else { std::env::var_os("HOME") };
    nha.map(|n| std::path::PathBuf::from(n).join("Desktop").display().to_string()).unwrap_or_default()
}

impl HoSoQuet {
    pub fn mac_dinh() -> Self {
        Self {
            ten: "Mặc định".into(),
            thiet_bi: String::new(),
            dpi: 300,
            mau: Mau::Mau,
            mat: Mat::HaiMat,
            jpeg_q: JPEG_Q_MAC_DINH,
            nghieng: true,
            tu_kho: true,
            trung_nap: true,
            do_trang: true,
            kho_giay: KhoGiay::TuDong,
            thu_muc_dich: thu_muc_desktop(),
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
            kho_giay: lay(&m, "kho_giay", md.kho_giay),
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
        // Xám không còn ở giao diện: hồ sơ cũ lưu Xám quét màu
        if self.mau == Mau::Xam {
            self.mau = Mau::Mau;
        }
        if !DPI_HOP_LE.contains(&self.dpi) {
            self.dpi = 300;
        }
        self.jpeg_q = self.jpeg_q.clamp(JPEG_Q_NHO_NHAT, JPEG_Q_LON_NHAT);
        // Chưa chọn thư mục lưu: mặc định Desktop
        if self.thu_muc_dich.trim().is_empty() {
            self.thu_muc_dich = thu_muc_desktop();
        }
    }

    pub fn cau_hinh_quet(&self) -> CauHinhQuet {
        CauHinhQuet { dpi: self.dpi, mau: self.mau, mat: self.mat, jpeg_q: self.jpeg_q, nghieng: self.nghieng, tu_kho: self.tu_kho && self.kho_giay == KhoGiay::TuDong, trung_nap: self.trung_nap, kho_giay: self.kho_giay }
    }
}

fn lay<T: DeserializeOwned>(m: &Map<String, Value>, khoa: &str, mac_dinh: T) -> T {
    m.get(khoa).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or(mac_dinh)
}

/// Hồ sơ mới ở cuối danh sách (tên "Hồ sơ mới", trùng thì thêm số). Trả về chỉ số.
pub fn them(ds: &mut Vec<HoSoQuet>) -> usize {
    ds.push(HoSoQuet { ten: ten_chua_co(ds, "Hồ sơ mới"), ..HoSoQuet::mac_dinh() });
    ds.len() - 1
}

/// Nhân bản hồ sơ `i` ngay sau nó, tên "<tên> (2)", "(3)"… Trả về chỉ số bản mới.
pub fn nhan_ban(ds: &mut Vec<HoSoQuet>, i: usize) -> Option<usize> {
    let goc = ds.get(i)?;
    let goc_ten = goc.ten.rsplit_once(" (").filter(|(_, d)| d.strip_suffix(')').is_some_and(|n| n.parse::<u32>().is_ok())).map_or(goc.ten.as_str(), |(t, _)| t).to_string();
    let moi = HoSoQuet { ten: ten_chua_co(ds, &goc_ten), ..goc.clone() };
    ds.insert(i + 1, moi);
    Some(i + 1)
}

/// Đổi tên hồ sơ `i`: không rỗng, không trùng tên khác (không phân biệt hoa thường).
pub fn doi_ten(ds: &mut [HoSoQuet], i: usize, ten: &str) -> Result<(), String> {
    let ten = ten.trim();
    if ten.is_empty() {
        return Err("Tên hồ sơ không được để trống".into());
    }
    if ds.iter().enumerate().any(|(k, h)| k != i && h.ten.trim().to_lowercase() == ten.to_lowercase()) {
        return Err(format!("Đã có hồ sơ tên \"{ten}\""));
    }
    ds.get_mut(i).ok_or("Không có hồ sơ này")?.ten = ten.to_string();
    Ok(())
}

/// Xoá hồ sơ `i`; không xoá hồ sơ cuối cùng.
pub fn xoa(ds: &mut Vec<HoSoQuet>, i: usize) -> Result<(), String> {
    if ds.len() <= 1 {
        return Err("Phải còn ít nhất một hồ sơ".into());
    }
    if i >= ds.len() {
        return Err("Không có hồ sơ này".into());
    }
    ds.remove(i);
    Ok(())
}

/// Chỉ số hồ sơ mặc định sau khi xoá `da_xoa` (hồ sơ nằm trước nó dồn lên một chỗ).
pub fn chi_so_sau_xoa(mac_dinh: usize, da_xoa: usize, so_con_lai: usize) -> usize {
    let m = if mac_dinh > da_xoa { mac_dinh - 1 } else { mac_dinh };
    m.min(so_con_lai.saturating_sub(1))
}

fn ten_chua_co(ds: &[HoSoQuet], goc: &str) -> String {
    let co = |t: &str| ds.iter().any(|h| h.ten.trim().to_lowercase() == t.to_lowercase());
    if !co(goc) {
        return goc.to_string();
    }
    (2..).map(|n| format!("{goc} ({n})")).find(|t| !co(t)).unwrap_or_default()
}

/// Tuỳ chọn nào máy hỗ trợ (theo báo cáo CAP của lần đặt cấu hình gần nhất). Mặc định: hỗ trợ hết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KhaNangMay {
    pub nghieng: bool,
    pub tu_kho: bool,
    pub trung_nap: bool,
}

impl Default for KhaNangMay {
    fn default() -> Self {
        Self { nghieng: true, tu_kho: true, trung_nap: true }
    }
}

impl KhaNangMay {
    // Nguồn báo cáo CAP chỉ có khi đã quét trên máy thật
    #[allow(dead_code)]
    /// Tuỳ chọn mà CAP của nó nằm trong danh sách bị DS bỏ qua thì coi là không hỗ trợ.
    pub fn tu_bao_cao(b: &super::twain::may_trang_thai::BaoCaoCap) -> Self {
        use super::twain::ffi::{CAP_DOUBLEFEEDDETECTION, ICAP_AUTOMATICBORDERDETECTION, ICAP_AUTOMATICDESKEW, ICAP_AUTOSIZE};
        let bo = |ma: u16| b.bo_qua.iter().any(|(m, _)| *m == ma);
        Self { nghieng: !bo(ICAP_AUTOMATICDESKEW), tu_kho: !(bo(ICAP_AUTOMATICBORDERDETECTION) && bo(ICAP_AUTOSIZE)), trung_nap: !bo(CAP_DOUBLEFEEDDETECTION) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kho_giay_mac_dinh_tu_dong_ho_so_cu_thieu_khoa_van_doc_duoc_va_a4_a3_giu_nguyen() {
        assert_eq!(HoSoQuet::mac_dinh().kho_giay, KhoGiay::TuDong);
        assert_eq!(HoSoQuet::doc_json(r#"{"ten":"Cũ","dpi":200}"#).unwrap().kho_giay, KhoGiay::TuDong);
        assert_eq!(HoSoQuet::doc_json(r#"{"kho_giay":"Linh tinh"}"#).unwrap().kho_giay, KhoGiay::TuDong);
        for k in [KhoGiay::A4, KhoGiay::A3] {
            let hs = HoSoQuet { kho_giay: k, ..HoSoQuet::mac_dinh() };
            assert_eq!(HoSoQuet::doc_json(&hs.ghi_json()).unwrap().kho_giay, k);
            let ch = hs.cau_hinh_quet();
            assert_eq!(ch.kho_giay, k);
            assert!(!ch.tu_kho, "khổ cố định thì không tự cắt theo mép");
        }
        assert!(HoSoQuet::mac_dinh().cau_hinh_quet().tu_kho);
    }

    #[test]
    fn mac_dinh_dung_quyet_dinh() {
        let h = HoSoQuet::mac_dinh();
        assert_eq!((h.dpi, h.mau, h.mat, h.jpeg_q), (300, Mau::Mau, Mat::HaiMat, 100));
        assert!(h.nghieng && h.tu_kho && h.trung_nap && h.do_trang);
        assert_eq!(h.chia, ChiaFile::MoiLanNap);
        assert!(!h.mo_boc_tach);
    }

    #[test]
    fn json_di_het_vong() {
        let mut h = HoSoQuet::mac_dinh();
        h.ten = "Hồ sơ \"A\"".into();
        h.dpi = 200;
        h.mau = Mau::DenTrang;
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
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":100}"#).unwrap().jpeg_q, 100);
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":250}"#).unwrap().jpeg_q, 100);
        assert_eq!(HoSoQuet::doc_json(r#"{"jpeg_q":-5}"#).unwrap().jpeg_q, 100, "sai kiểu: lấy mặc định");
    }

    #[test]
    fn ho_so_cu_luu_xam_duoc_chuyen_thanh_mau() {
        let h = HoSoQuet::doc_json(r#"{"ten":"Xám cũ","dpi":200,"mau":"Xam","jpeg_q":60}"#).unwrap();
        assert_eq!((h.mau, h.dpi, h.jpeg_q, h.ten.as_str()), (Mau::Mau, 200, 60, "Xám cũ"));
        assert_eq!(HoSoQuet::doc_json(r#"{"mau":"DenTrang"}"#).unwrap().mau, Mau::DenTrang);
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
        assert_eq!((c.dpi, c.jpeg_q, c.mau, c.mat), (300, 100, Mau::Mau, Mat::HaiMat));
    }

    fn ds3() -> Vec<HoSoQuet> {
        ["Màu", "Xám", "Đất đai"].iter().map(|t| HoSoQuet { ten: (*t).into(), ..HoSoQuet::mac_dinh() }).collect()
    }

    #[test]
    fn nhan_ban_dat_ten_hau_to_so_khong_trung() {
        let mut ds = ds3();
        assert_eq!(nhan_ban(&mut ds, 0), Some(1));
        assert_eq!(ds[1].ten, "Màu (2)");
        assert_eq!(nhan_ban(&mut ds, 1), Some(2), "nhân bản của bản nhân bản vẫn lấy tên gốc");
        assert_eq!(ds[2].ten, "Màu (3)");
        assert_eq!(nhan_ban(&mut ds, 9), None);
        assert_eq!(ds.len(), 5);
    }

    #[test]
    fn doi_ten_tu_choi_trung_hoac_rong_nhung_cho_giu_ten_cu() {
        let mut ds = ds3();
        assert!(doi_ten(&mut ds, 0, "xám").is_err(), "trùng không phân biệt hoa thường");
        assert!(doi_ten(&mut ds, 0, "   ").is_err());
        assert!(doi_ten(&mut ds, 0, "Màu").is_ok(), "giữ nguyên tên của chính nó");
        doi_ten(&mut ds, 0, " Màu 600 ").unwrap();
        assert_eq!(ds[0].ten, "Màu 600");
    }

    #[test]
    fn xoa_giu_it_nhat_mot_ho_so() {
        let mut ds = ds3();
        xoa(&mut ds, 1).unwrap();
        assert_eq!(ds.iter().map(|h| h.ten.as_str()).collect::<Vec<_>>(), ["Màu", "Đất đai"]);
        xoa(&mut ds, 0).unwrap();
        assert!(xoa(&mut ds, 0).is_err(), "hồ sơ cuối cùng");
        assert_eq!(ds.len(), 1);
    }

    #[test]
    fn them_ho_so_moi_ten_khong_trung() {
        let mut ds = ds3();
        assert_eq!(them(&mut ds), 3);
        assert_eq!(them(&mut ds), 4);
        assert_eq!((ds[3].ten.as_str(), ds[4].ten.as_str()), ("Hồ sơ mới", "Hồ sơ mới (2)"));
    }

    #[test]
    fn chi_so_mac_dinh_dich_theo_khi_xoa() {
        assert_eq!(chi_so_sau_xoa(2, 0, 2), 1);
        assert_eq!(chi_so_sau_xoa(0, 2, 2), 0);
        assert_eq!(chi_so_sau_xoa(1, 1, 2), 1, "xoá chính hồ sơ mặc định thì lấy hồ sơ kế");
        assert_eq!(chi_so_sau_xoa(2, 2, 2), 1, "kẹp trong danh sách");
    }

    #[test]
    fn kha_nang_may_tu_bao_cao_cap() {
        use super::super::twain::ffi::{CAP_DOUBLEFEEDDETECTION, ICAP_AUTOMATICDESKEW};
        use super::super::twain::may_trang_thai::BaoCaoCap;
        assert_eq!(KhaNangMay::tu_bao_cao(&BaoCaoCap::default()), KhaNangMay::default());
        let b = BaoCaoCap { da_dat: vec![], bo_qua: vec![(CAP_DOUBLEFEEDDETECTION, 3), (ICAP_AUTOMATICDESKEW, 3)] };
        assert_eq!(KhaNangMay::tu_bao_cao(&b), KhaNangMay { nghieng: false, tu_kho: true, trung_nap: false });
    }
}
