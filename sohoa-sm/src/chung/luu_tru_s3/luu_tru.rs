//! Nơi lưu PDF sau khi quét: ổ cứng, MinIO (LAN), Amazon S3, Google Cloud Storage. Ba đích đám mây dùng chung một
//! máy khách S3 (`s3.rs`). Phần không bí mật (endpoint, vùng, bucket, tiền tố) lưu trong cấu hình dạng JSON; khoá
//! truy cập và khoá bí mật chỉ nằm trong kho khoá mã hoá của app (`bi_mat.rs`), không bao giờ vào JSON hay log.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use zeroize::Zeroizing;

/// Thư mục trong một bucket: nơi duyệt lần trước của một kho, nơi một nguồn trỏ tới, nơi lưu PDF / kết quả.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViTriKho {
    pub bucket: String,
    /// Đã chuẩn hoá: rỗng hoặc "a/b/".
    pub tien_to: String,
    /// Vùng đã dò được của bucket (Amazon S3); rỗng = chưa biết.
    pub vung: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoaiLuuTru {
    OCung,
    MinIo,
    S3,
    Gcs,
}

impl LoaiLuuTru {
    /// Khoá ngắn để đặt tên mục trong kho bí mật.
    pub fn khoa(self) -> &'static str {
        match self {
            LoaiLuuTru::OCung => "o-cung",
            LoaiLuuTru::MinIo => "minio",
            LoaiLuuTru::S3 => "s3",
            LoaiLuuTru::Gcs => "gcs",
        }
    }

    pub fn la_may_chu(self) -> bool {
        self != LoaiLuuTru::OCung
    }
}

/// Phần không bí mật của một đích đám mây.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DichMay {
    /// URL gốc của máy chủ (MinIO: tự nhập, http được phép trong LAN). S3 / GCS: tự suy ra, bỏ qua ô này.
    pub endpoint: String,
    /// Vùng (S3: "ap-southeast-1"; MinIO: "us-east-1" nếu không đổi; GCS: "auto").
    pub vung: String,
    pub bucket: String,
    /// Thư mục con trong bucket; có thể rỗng.
    pub tien_to: String,
}

impl DichMay {
    pub fn mac_dinh(loai: LoaiLuuTru) -> Self {
        match loai {
            LoaiLuuTru::MinIo => Self { endpoint: String::new(), vung: "us-east-1".into(), bucket: String::new(), tien_to: String::new() },
            LoaiLuuTru::S3 => Self { endpoint: String::new(), vung: "ap-southeast-1".into(), bucket: String::new(), tien_to: String::new() },
            LoaiLuuTru::Gcs => Self { endpoint: GCS_ENDPOINT.into(), vung: "auto".into(), bucket: String::new(), tien_to: String::new() },
            LoaiLuuTru::OCung => Self { endpoint: String::new(), vung: String::new(), bucket: String::new(), tien_to: String::new() },
        }
    }
}

pub const GCS_ENDPOINT: &str = "https://storage.googleapis.com";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CauHinhLuuTru {
    /// `OCung`: chỉ ở máy. Loại khác: ghi ở máy rồi tải thêm lên kho `kho_ma` (loại của kho đó).
    pub loai: LoaiLuuTru,
    /// Thư mục ghi PDF ở máy (luôn ghi ở máy trước, cả khi tải thêm lên đám mây). Trống = chưa có, xem `nhan_thu_muc_cu`.
    pub thu_muc: String,
    /// Ba đích khai trực tiếp của bản cũ: chỉ còn để đọc và chuyển thành kho đã đăng nhập (xem `kho_dang_nhap`), rồi để trống.
    pub minio: DichMay,
    pub s3: DichMay,
    pub gcs: DichMay,
    /// Mã kho đã đăng nhập (danh sách chung của ứng dụng) nhận bản tải lên; rỗng = chưa chọn.
    pub kho_ma: String,
    /// Bucket và thư mục trong kho đó.
    pub vi_tri: ViTriKho,
}

impl Default for CauHinhLuuTru {
    fn default() -> Self {
        Self { loai: LoaiLuuTru::OCung, thu_muc: String::new(), minio: DichMay::mac_dinh(LoaiLuuTru::MinIo), s3: DichMay::mac_dinh(LoaiLuuTru::S3), gcs: DichMay::mac_dinh(LoaiLuuTru::Gcs), kho_ma: String::new(), vi_tri: ViTriKho::default() }
    }
}

fn lay<T: DeserializeOwned>(m: &Map<String, Value>, khoa: &str, mac_dinh: T) -> T {
    m.get(khoa).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or(mac_dinh)
}

fn doc_dich(m: &Map<String, Value>, khoa: &str, md: DichMay) -> DichMay {
    let Some(Value::Object(d)) = m.get(khoa) else { return md };
    DichMay { endpoint: lay(d, "endpoint", md.endpoint), vung: lay(d, "vung", md.vung), bucket: lay(d, "bucket", md.bucket), tien_to: lay(d, "tien_to", md.tien_to) }
}

impl CauHinhLuuTru {
    /// Đọc từ JSON của cấu hình: rỗng, hỏng hay thiếu khoá thì lấy mặc định (ổ cứng).
    pub fn doc_json(s: &str) -> Self {
        let md = Self::default();
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(s) else { return md };
        Self {
            loai: lay(&m, "loai", md.loai),
            thu_muc: lay(&m, "thu_muc", md.thu_muc),
            minio: doc_dich(&m, "minio", md.minio),
            s3: doc_dich(&m, "s3", md.s3),
            gcs: doc_dich(&m, "gcs", md.gcs),
            kho_ma: lay::<String>(&m, "kho_ma", md.kho_ma).trim().to_string(),
            vi_tri: {
                let v: ViTriKho = lay(&m, "vi_tri", md.vi_tri);
                ViTriKho { bucket: v.bucket.trim().to_string(), tien_to: chuan_hoa_tien_to(&v.tien_to), vung: v.vung.trim().to_string() }
            },
        }
    }

    /// Cấu hình cũ chưa có thư mục ở nơi lưu: lấy thư mục của hồ sơ cũ, trống nữa thì Desktop. `true` khi có đổi.
    pub fn nhan_thu_muc_cu(&mut self, thu_muc_ho_so: &str, thu_muc_desktop: &str) -> bool {
        if !self.thu_muc.trim().is_empty() {
            return false;
        }
        let cu = thu_muc_ho_so.trim();
        self.thu_muc = if cu.is_empty() { thu_muc_desktop.to_string() } else { cu.to_string() };
        true
    }

    pub fn ghi_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Khoá truy cập của một đích đám mây (đọc từ kho bí mật). Không `Debug` / `Clone` dữ liệu bí mật.
pub struct KhoaTruyCap {
    pub access: String,
    pub bi_mat: Zeroizing<String>,
}

/// Google Cloud Storage đăng nhập bằng file khoá JSON service account thay khoá HMAC: lưu cùng chỗ với khoá HMAC,
/// `access` = `sa:<email>`, `bi_mat` = đường dẫn file khoá (nội dung file không chép vào đâu).
pub const TIEN_TO_SA: &str = "sa:";

impl KhoaTruyCap {
    pub fn service_account(email: &str, file_khoa: &str) -> Self {
        Self { access: format!("{TIEN_TO_SA}{}", email.trim()), bi_mat: Zeroizing::new(file_khoa.trim().to_string()) }
    }

    /// Đường dẫn file khoá service account nếu khoá này là service account.
    pub fn file_sa(&self) -> Option<&str> {
        self.access.trim().starts_with(TIEN_TO_SA).then(|| self.bi_mat.trim())
    }
}

impl std::fmt::Debug for KhoaTruyCap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KhoaTruyCap").finish_non_exhaustive()
    }
}

/// Tiền tố đối tượng: bỏ khoảng trắng và dấu `/` hai đầu; không rỗng thì thêm một `/` cuối ("a/b/").
pub fn chuan_hoa_tien_to(t: &str) -> String {
    let t = t.trim().replace('\\', "/");
    let t = t.trim_matches('/');
    let mut ra = String::new();
    for doan in t.split('/').filter(|d| !d.trim().is_empty()) {
        ra.push_str(doan.trim());
        ra.push('/');
    }
    ra
}

/// Kiểm tra cấu hình đích đám mây trước khi dùng. Trả lời bằng câu báo cho người dùng.
pub fn kiem_hop_le(loai: LoaiLuuTru, d: &DichMay, truy_cap: Option<&KhoaTruyCap>) -> Result<(), String> {
    if !loai.la_may_chu() {
        return Ok(());
    }
    let tien_to = chuan_hoa_tien_to(&d.tien_to);
    if tien_to.split('/').any(|x| x == "." || x == "..") {
        return Err("Thư mục con (tiền tố) không được chứa '.' hoặc '..'.".into());
    }
    if loai == LoaiLuuTru::MinIo {
        let e = d.endpoint.trim();
        if e.is_empty() {
            return Err("Chưa nhập địa chỉ máy chủ MinIO (ví dụ http://192.168.1.10:9000).".into());
        }
        match url_endpoint(e) {
            Some(_) => {}
            None => return Err("Địa chỉ máy chủ phải bắt đầu bằng http:// hoặc https:// và có tên máy.".into()),
        }
    }
    if loai == LoaiLuuTru::S3 && d.vung.trim().is_empty() {
        return Err("Chưa nhập vùng (region) của Amazon S3, ví dụ ap-southeast-1.".into());
    }
    let b = d.bucket.trim();
    if b.is_empty() {
        return Err("Chưa nhập tên bucket.".into());
    }
    if b.contains(['/', '\\', ' ', '?', '#', '%']) || b.chars().any(char::is_control) {
        return Err("Tên bucket không được chứa khoảng trắng hay dấu / \\ ? # %.".into());
    }
    match truy_cap {
        Some(k) if !k.access.trim().is_empty() && !k.bi_mat.trim().is_empty() => Ok(()),
        _ => Err("Chưa nhập khoá truy cập (Access key) và khoá bí mật (Secret key).".into()),
    }
}

/// `s3://bucket/tiền-tố` (Google Cloud Storage: `gs://…`) để hiện cho người dùng.
pub fn duong_dan_hien(loai: LoaiLuuTru, d: &DichMay) -> String {
    let tien_to = chuan_hoa_tien_to(&d.tien_to);
    let tien_to = tien_to.trim_end_matches('/');
    let giao_thuc = if loai == LoaiLuuTru::Gcs { "gs" } else { "s3" };
    if tien_to.is_empty() { format!("{giao_thuc}://{}", d.bucket.trim()) } else { format!("{giao_thuc}://{}/{tien_to}", d.bucket.trim()) }
}

/// Tên một thư mục con (một cấp) để tạo trong bucket: trả tên đã bỏ khoảng trắng hai đầu, hoặc câu báo lỗi.
pub fn kiem_ten_thu_muc(t: &str) -> Result<String, String> {
    let t = t.trim();
    if t.is_empty() {
        return Err("Nhập tên thư mục.".into());
    }
    if t.contains(['/', '\\']) {
        return Err("Tên thư mục chỉ một cấp: không chứa dấu / hay \\ (vào thư mục rồi tạo tiếp).".into());
    }
    if t == "." || t == ".." || t.chars().any(char::is_control) {
        return Err("Tên thư mục không hợp lệ.".into());
    }
    if t.len() > 200 {
        return Err("Tên thư mục quá dài (tối đa 200 ký tự).".into());
    }
    Ok(t.to_string())
}

/// `http(s)://host[:port]` hợp lệ (không đường dẫn, không thông tin đăng nhập) → URL gốc.
pub fn url_endpoint(s: &str) -> Option<url::Url> {
    let u = url::Url::parse(s.trim()).ok()?;
    let ok = matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty()) && u.username().is_empty() && u.password().is_none();
    ok.then_some(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn khoa(a: &str, b: &str) -> KhoaTruyCap {
        KhoaTruyCap { access: a.into(), bi_mat: Zeroizing::new(b.into()) }
    }

    #[test]
    fn json_di_het_vong_va_hong_thi_mac_dinh() {
        let mut c = CauHinhLuuTru::default();
        c.loai = LoaiLuuTru::MinIo;
        c.minio = DichMay { endpoint: "http://192.168.1.10:9000".into(), vung: "us-east-1".into(), bucket: "sao-mai".into(), tien_to: "quet/2026".into() };
        assert_eq!(CauHinhLuuTru::doc_json(&c.ghi_json()), c);
        for s in ["", "abc", "[1]", "{\"loai\":\"Khac\"}"] {
            assert_eq!(CauHinhLuuTru::doc_json(s).loai, LoaiLuuTru::OCung, "{s:?}");
        }
        let thieu = CauHinhLuuTru::doc_json(r#"{"loai":"S3","s3":{"bucket":"b"}}"#);
        assert_eq!((thieu.loai, thieu.s3.bucket.as_str(), thieu.s3.vung.as_str()), (LoaiLuuTru::S3, "b", "ap-southeast-1"));
        assert_eq!(thieu.gcs.endpoint, GCS_ENDPOINT);
    }

    #[test]
    fn json_cau_hinh_khong_chua_khoa_bi_mat() {
        let j = CauHinhLuuTru::default().ghi_json();
        assert!(!j.contains("secret") && !j.contains("access") && !j.contains("bi_mat"));
    }

    #[test]
    fn tien_to_duoc_chuan_hoa() {
        assert_eq!(chuan_hoa_tien_to(""), "");
        assert_eq!(chuan_hoa_tien_to("  /quet//2026/ "), "quet/2026/");
        assert_eq!(chuan_hoa_tien_to("a\\b"), "a/b/");
    }

    #[test]
    fn kiem_hop_le_theo_tung_loai() {
        let k = khoa("AKIA", "bimat");
        let minio = DichMay { endpoint: "http://192.168.1.10:9000".into(), bucket: "b".into(), ..DichMay::mac_dinh(LoaiLuuTru::MinIo) };
        assert_eq!(kiem_hop_le(LoaiLuuTru::MinIo, &minio, Some(&k)), Ok(()));
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { endpoint: String::new(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { endpoint: "ftp://x".into(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { endpoint: "http://u:p@host".into(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { bucket: " ".into(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { bucket: "a b".into(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &DichMay { tien_to: "a/../b".into(), ..minio.clone() }, Some(&k)).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &minio, None).is_err());
        assert!(kiem_hop_le(LoaiLuuTru::MinIo, &minio, Some(&khoa("AKIA", " "))).is_err());
        let s3 = DichMay { bucket: "b".into(), ..DichMay::mac_dinh(LoaiLuuTru::S3) };
        assert_eq!(kiem_hop_le(LoaiLuuTru::S3, &s3, Some(&k)), Ok(()));
        assert!(kiem_hop_le(LoaiLuuTru::S3, &DichMay { vung: String::new(), ..s3 }, Some(&k)).is_err());
        let gcs = DichMay { bucket: "b".into(), ..DichMay::mac_dinh(LoaiLuuTru::Gcs) };
        assert_eq!(kiem_hop_le(LoaiLuuTru::Gcs, &gcs, Some(&k)), Ok(()));
        assert_eq!(kiem_hop_le(LoaiLuuTru::OCung, &gcs, None), Ok(()));
    }

    #[test]
    fn noi_luu_theo_kho_di_het_vong_va_thieu_thi_mac_dinh() {
        let c = CauHinhLuuTru { loai: LoaiLuuTru::MinIo, thu_muc: "/quet".into(), kho_ma: "k1".into(), vi_tri: ViTriKho { bucket: "kho".into(), tien_to: "quet/2026/".into(), vung: "ap-southeast-1".into() }, ..Default::default() };
        assert_eq!(CauHinhLuuTru::doc_json(&c.ghi_json()), c);
        let thieu = CauHinhLuuTru::doc_json(r#"{"loai":"S3"}"#);
        assert_eq!((thieu.kho_ma.as_str(), thieu.vi_tri.bucket.as_str()), ("", ""));
        let le = CauHinhLuuTru::doc_json(r#"{"loai":"S3","kho_ma":" k2 ","vi_tri":{"bucket":" b ","tien_to":"/x//y"}}"#);
        assert_eq!((le.kho_ma.as_str(), le.vi_tri.bucket.as_str(), le.vi_tri.tien_to.as_str()), ("k2", "b", "x/y/"), "chuẩn hoá khi đọc");
        assert!(!c.ghi_json().contains("secret"));
    }

    #[test]
    fn ten_thu_muc_moi_mot_cap_va_hop_le() {
        assert_eq!(kiem_ten_thu_muc("  HS-01 "), Ok("HS-01".to_string()));
        for sai in ["", "   ", "a/b", "a\\b", ".", "..", "a\nb"] {
            assert!(kiem_ten_thu_muc(sai).is_err(), "{sai:?}");
        }
        assert!(kiem_ten_thu_muc(&"x".repeat(201)).is_err());
    }

    #[test]
    fn duong_dan_hien_theo_loai() {
        let d = DichMay { endpoint: "http://10.20.0.50:9000".into(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "/quet//2026/".into() };
        assert_eq!(duong_dan_hien(LoaiLuuTru::MinIo, &d), "s3://kho/quet/2026");
        assert_eq!(duong_dan_hien(LoaiLuuTru::Gcs, &DichMay { tien_to: String::new(), ..d }), "gs://kho");
    }

    #[test]
    fn debug_cua_khoa_khong_lo_gia_tri() {
        let k = khoa("AKIA123", "BIMAT-XYZ");
        let s = format!("{k:?}");
        assert!(!s.contains("AKIA123") && !s.contains("BIMAT-XYZ"));
    }
}
