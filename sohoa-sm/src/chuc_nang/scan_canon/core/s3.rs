//! Máy khách S3 dùng chung cho MinIO, Amazon S3 và Google Cloud Storage (API XML tương thích S3, khoá HMAC).
//!
//! `rusty-s3` chỉ dựng URL ký sẵn SigV4; việc gửi do `ureq` (đã có trong app) làm. Mỗi lần gửi ký URL mới nên thử lại
//! không dính URL hết hạn. Khoá bí mật chỉ đi vào bộ ký, không vào log, thông báo lỗi hay URL hiển thị.

use std::path::Path;
use std::time::Duration;

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use url::Url;

use super::luu_tru::{chuan_hoa_tien_to, kiem_hop_le, url_endpoint, DichMay, KhoaTruyCap, LoaiLuuTru};

/// URL ký sẵn có hiệu lực chừng này (đủ cho một PDF lớn trên mạng chậm).
const HAN_URL: Duration = Duration::from_secs(3600);
const HAN_NOI: Duration = Duration::from_secs(15);
/// Hết thời gian cho cả một yêu cầu tải PDF.
const HAN_TAI: Duration = Duration::from_secs(900);
/// Hết thời gian cho kiểm tra kết nối (file thử rất nhỏ).
const HAN_KIEM_TRA: Duration = Duration::from_secs(25);
const LOAI_PDF: &str = "application/pdf";
/// Số lần gửi tối đa (kể cả lần đầu) cho một PDF và nghỉ ban đầu giữa hai lần (nhân đôi mỗi lần).
pub const SO_LAN_TOI_DA: u32 = 3;
pub const NGHI_THU_LAI: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoiS3 {
    /// Cấu hình sai (địa chỉ, tên bucket…): không gửi gì.
    CauHinh(String),
    /// 403 với mã `InvalidAccessKeyId` / `SignatureDoesNotMatch`.
    SaiKhoa,
    /// Khoá đúng nhưng không được ghi vào bucket.
    TuChoi,
    KhongCoBucket,
    /// Vùng (region) khai sai so với bucket.
    SaiVung,
    /// Đồng hồ máy lệch quá nhiều so với máy chủ.
    LechGio,
    /// Không nối được: DNS, cổng, hết giờ, rớt mạng.
    Mang(String),
    Tls(String),
    /// 5xx / 429 của máy chủ.
    MayChu(u16),
    Khac(u16, String),
    /// Đọc file PDF cục bộ lỗi.
    Tep(String),
}

impl LoiS3 {
    pub fn chu(&self) -> String {
        match self {
            LoiS3::CauHinh(s) => s.clone(),
            LoiS3::SaiKhoa => "Sai khoá truy cập hoặc khoá bí mật (Access key / Secret key).".into(),
            LoiS3::TuChoi => "Khoá đúng nhưng không có quyền ghi vào bucket này.".into(),
            LoiS3::KhongCoBucket => "Không có bucket này (kiểm tra tên bucket).".into(),
            LoiS3::SaiVung => "Vùng (region) không khớp với bucket.".into(),
            LoiS3::LechGio => "Đồng hồ máy tính lệch giờ so với máy chủ; chỉnh lại giờ rồi thử lại.".into(),
            LoiS3::Mang(s) => format!("Không kết nối được mạng: {s}"),
            LoiS3::Tls(s) => format!("Lỗi chứng chỉ bảo mật (TLS): {s}"),
            LoiS3::MayChu(m) => format!("Máy chủ lưu trữ báo lỗi (HTTP {m}); thử lại sau."),
            LoiS3::Khac(m, s) if s.is_empty() => format!("Máy chủ lưu trữ từ chối (HTTP {m})."),
            LoiS3::Khac(m, s) => format!("Máy chủ lưu trữ từ chối (HTTP {m}): {s}"),
            LoiS3::Tep(s) => format!("Không đọc được file PDF: {s}"),
        }
    }

    /// Lỗi tạm thời đáng thử lại; sai khoá / thiếu bucket / TLS thử lại cũng vô ích.
    pub fn thu_lai_duoc(&self) -> bool {
        matches!(self, LoiS3::Mang(_) | LoiS3::MayChu(_))
    }
}

/// Giá trị thẻ `<Code>` trong thân lỗi XML của S3.
fn ma_loi_xml(than: &str) -> Option<&str> {
    let sau = than.split_once("<Code>")?.1;
    Some(sau.split_once("</Code>")?.0.trim())
}

/// Mã trạng thái + thân phản hồi → kết quả. 2xx là thành công.
pub(crate) fn phan_loai(trang_thai: u16, than: &str) -> Result<(), LoiS3> {
    if (200..300).contains(&trang_thai) {
        return Ok(());
    }
    let ma = ma_loi_xml(than).unwrap_or("");
    Err(match (trang_thai, ma) {
        (_, "InvalidAccessKeyId" | "SignatureDoesNotMatch" | "InvalidSecurity" | "AuthorizationQueryParametersError") => LoiS3::SaiKhoa,
        (_, "NoSuchBucket") | (404, "") => LoiS3::KhongCoBucket,
        (_, "AuthorizationHeaderMalformed" | "PermanentRedirect" | "IllegalLocationConstraintException") => LoiS3::SaiVung,
        (301 | 307 | 308, _) => LoiS3::SaiVung,
        (_, "RequestTimeTooSkewed") => LoiS3::LechGio,
        (_, "AccessDenied" | "AllAccessDisabled" | "AccountProblem") | (403, "") => LoiS3::TuChoi,
        (429, _) | (500..=599, _) => LoiS3::MayChu(trang_thai),
        (m, _) => LoiS3::Khac(m, ma.to_string()),
    })
}

fn tu_ureq(e: &ureq::Error) -> LoiS3 {
    match e {
        ureq::Error::Timeout(_) => LoiS3::Mang("hết thời gian chờ".into()),
        ureq::Error::HostNotFound => LoiS3::Mang("không tìm thấy máy chủ (kiểm tra địa chỉ)".into()),
        ureq::Error::ConnectionFailed => LoiS3::Mang("không nối được tới máy chủ (kiểm tra địa chỉ, cổng, tường lửa)".into()),
        ureq::Error::Io(io) => LoiS3::Mang(match io.kind() {
            std::io::ErrorKind::ConnectionRefused => "máy chủ từ chối kết nối (sai cổng hoặc dịch vụ chưa chạy)".to_string(),
            std::io::ErrorKind::TimedOut => "hết thời gian chờ".to_string(),
            _ => "kết nối bị ngắt".to_string(),
        }),
        ureq::Error::Tls(m) => LoiS3::Tls((*m).to_string()),
        ureq::Error::BadUri(_) => LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()),
        other => {
            let s = other.to_string();
            if s.to_lowercase().contains("certificate") || s.to_lowercase().contains("tls") {
                LoiS3::Tls("chứng chỉ máy chủ không hợp lệ hoặc không tin cậy".into())
            } else {
                LoiS3::Mang("lỗi giao thức khi nói chuyện với máy chủ".into())
            }
        }
    }
}

/// Chạy `viec` tối đa `toi_da` lần; chỉ thử lại khi lỗi là tạm thời, nghỉ `nghi`, `2 × nghi`, … giữa các lần.
pub fn thu_lai<T>(toi_da: u32, nghi: Duration, mut viec: impl FnMut() -> Result<T, LoiS3>) -> Result<T, LoiS3> {
    let mut lan = 1;
    loop {
        match viec() {
            Err(e) if e.thu_lai_duoc() && lan < toi_da => {
                std::thread::sleep(nghi * 2u32.pow(lan - 1));
                lan += 1;
            }
            kq => return kq,
        }
    }
}

pub struct KhachS3 {
    bucket: Bucket,
    cred: Credentials,
    /// Đã chuẩn hoá: rỗng hoặc "a/b/".
    tien_to: String,
    agent: ureq::Agent,
}

fn tao_agent(han: Duration) -> ureq::Agent {
    // 3xx không đi theo: sai vùng phải báo rõ chứ không được chuyển sang máy chủ khác với bản ký cũ
    ureq::Agent::config_builder().timeout_connect(Some(HAN_NOI)).timeout_global(Some(han)).http_status_as_error(false).max_redirects(0).build().into()
}

impl KhachS3 {
    /// Dựng trực tiếp từ URL gốc, kiểu URL, bucket, vùng (dùng cho test và cho `tu_cau_hinh`).
    pub fn moi(endpoint: Url, kieu: UrlStyle, bucket: &str, vung: &str, cred: Credentials, tien_to: &str, han: Duration) -> Result<Self, LoiS3> {
        let b = Bucket::new(endpoint, kieu, bucket.to_string(), vung.to_string()).map_err(|_| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?;
        Ok(Self { bucket: b, cred, tien_to: chuan_hoa_tien_to(tien_to), agent: tao_agent(han) })
    }

    /// Theo đích đã chọn: MinIO dùng endpoint tự nhập (URL kiểu đường dẫn), Amazon S3 dùng endpoint theo vùng,
    /// GCS dùng endpoint cố định với vùng "auto".
    pub fn tu_cau_hinh(loai: LoaiLuuTru, d: &DichMay, k: &KhoaTruyCap, kiem_tra: bool) -> Result<Self, LoiS3> {
        kiem_hop_le(loai, d, Some(k)).map_err(LoiS3::CauHinh)?;
        let bucket = d.bucket.trim();
        let (endpoint, kieu, vung) = match loai {
            LoaiLuuTru::MinIo => (url_endpoint(&d.endpoint).ok_or_else(|| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?, UrlStyle::Path, d.vung.trim().to_string()),
            LoaiLuuTru::S3 => {
                let vung = d.vung.trim().to_string();
                let ep = Url::parse(&format!("https://s3.{vung}.amazonaws.com")).map_err(|_| LoiS3::CauHinh("Vùng (region) không hợp lệ.".into()))?;
                // Tên bucket có dấu chấm không khớp chứng chỉ *.s3.<vùng>.amazonaws.com ở kiểu tên miền
                (ep, if bucket.contains('.') { UrlStyle::Path } else { UrlStyle::VirtualHost }, vung)
            }
            LoaiLuuTru::Gcs => (Url::parse(super::luu_tru::GCS_ENDPOINT).map_err(|e| LoiS3::CauHinh(e.to_string()))?, UrlStyle::Path, "auto".to_string()),
            LoaiLuuTru::OCung => return Err(LoiS3::CauHinh("Ổ cứng không dùng máy khách S3.".into())),
        };
        let vung = if vung.is_empty() { "us-east-1".to_string() } else { vung };
        Self::moi(endpoint, kieu, bucket, &vung, Credentials::new(k.access.trim(), k.bi_mat.trim()), &d.tien_to, if kiem_tra { HAN_KIEM_TRA } else { HAN_TAI })
    }

    /// Khoá đối tượng của file `ten` (tên file đơn, không có dấu `/`).
    pub fn khoa_doi_tuong(&self, ten: &str) -> Result<String, LoiS3> {
        if ten.is_empty() || ten.contains(['/', '\\']) || ten == "." || ten == ".." {
            return Err(LoiS3::CauHinh(format!("Tên file không hợp lệ để tải lên: {ten}")));
        }
        Ok(format!("{}{ten}", self.tien_to))
    }

    /// Mô tả đích cho người dùng: "bucket/tiền-tố".
    pub fn mo_ta(&self) -> String {
        format!("{}/{}", self.bucket.name(), self.tien_to)
    }

    fn doc_phan_hoi(&self, kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<(), LoiS3> {
        match kq {
            Ok(mut r) => {
                let trang_thai = r.status().as_u16();
                let than = if (200..300).contains(&trang_thai) { String::new() } else { r.body_mut().read_to_string().unwrap_or_default() };
                phan_loai(trang_thai, &than.chars().take(2048).collect::<String>())
            }
            Err(e) => Err(tu_ureq(&e)),
        }
    }

    /// Một lần tải `tep` lên khoá `khoa` (không thử lại).
    fn gui_tep(&self, tep: &Path, khoa: &str) -> Result<(), LoiS3> {
        let file = std::fs::File::open(tep).map_err(|e| LoiS3::Tep(format!("{}: {}", tep.display(), e)))?;
        let mut hanh_dong = self.bucket.put_object(Some(&self.cred), khoa);
        hanh_dong.headers_mut().insert("content-type", LOAI_PDF);
        let url = hanh_dong.sign(HAN_URL);
        self.doc_phan_hoi(self.agent.put(url.as_str()).header("content-type", LOAI_PDF).send(file))
    }

    /// Tải `tep` lên `{tiền tố}{tên file}`, thử lại lỗi tạm thời.
    pub fn tai_tep(&self, tep: &Path, toi_da: u32, nghi: Duration) -> Result<String, LoiS3> {
        let ten = tep.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let khoa = self.khoa_doi_tuong(ten)?;
        thu_lai(toi_da, nghi, || self.gui_tep(tep, &khoa))?;
        Ok(khoa)
    }

    fn gui_nho(&self, khoa: &str, than: &[u8]) -> Result<(), LoiS3> {
        let mut hanh_dong = self.bucket.put_object(Some(&self.cred), khoa);
        hanh_dong.headers_mut().insert("content-type", "text/plain");
        let url = hanh_dong.sign(HAN_URL);
        self.doc_phan_hoi(self.agent.put(url.as_str()).header("content-type", "text/plain").send(than))
    }

    fn xoa_khoa(&self, khoa: &str) -> Result<(), LoiS3> {
        let url = self.bucket.delete_object(Some(&self.cred), khoa).sign(HAN_URL);
        self.doc_phan_hoi(self.agent.delete(url.as_str()).call())
    }

    /// Kiểm tra kết nối: ghi một file thử rất nhỏ dưới tiền tố rồi xoá. Ghi được là đủ (xoá không được vẫn coi là ổn:
    /// khoá chỉ có quyền ghi thường không có quyền xoá). Trả về câu mô tả đích khi tốt.
    pub fn kiem_tra(&self) -> Result<String, LoiS3> {
        let mut ngau = [0u8; 6];
        getrandom::getrandom(&mut ngau).map_err(|e| LoiS3::CauHinh(format!("không tạo được tên file thử: {e}")))?;
        let hex: String = ngau.iter().map(|b| format!("{b:02x}")).collect();
        let khoa = self.khoa_doi_tuong(&format!(".sohoa-sm-kiem-tra-{hex}.tmp"))?;
        self.gui_nho(&khoa, b"sohoa-sm kiem tra ket noi")?;
        let _ = self.xoa_khoa(&khoa);
        Ok(self.mo_ta())
    }
}

/// Máy chủ S3 giả trong luồng test: trả lời theo kịch bản và ghi lại yêu cầu nhận được.
#[cfg(test)]
pub(crate) mod may_chu_gia {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone)]
    pub(crate) struct YeuCau {
        pub phuong_thuc: String,
        pub duong_dan: String,
        pub truy_van: String,
        pub dau: Vec<(String, String)>,
        pub than: Vec<u8>,
    }

    impl YeuCau {
        pub(crate) fn dau(&self, ten: &str) -> Option<&str> {
            self.dau.iter().find(|(k, _)| k.eq_ignore_ascii_case(ten)).map(|(_, v)| v.as_str())
        }
    }

    /// (trạng thái, thân) cho yêu cầu thứ `n` (từ 0).
    pub(crate) type KichBan = Arc<dyn Fn(&YeuCau, usize) -> (u16, String) + Send + Sync>;

    pub(crate) struct MayChuGia {
        pub cong: u16,
        pub yeu_cau: Arc<Mutex<Vec<YeuCau>>>,
        dung: Arc<AtomicBool>,
    }

    impl MayChuGia {
        pub(crate) fn chay(kich_ban: KichBan) -> Self {
            let nghe = TcpListener::bind("127.0.0.1:0").expect("mở cổng thử");
            let cong = nghe.local_addr().unwrap().port();
            let (yeu_cau, dung) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
            let (ghi, dung2) = (yeu_cau.clone(), dung.clone());
            std::thread::spawn(move || {
                for kn in nghe.incoming() {
                    if dung2.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(mut kn) = kn else { continue };
                    let Some(yc) = doc_yeu_cau(&mut kn) else { continue };
                    let n = {
                        let mut g = ghi.lock().unwrap();
                        g.push(yc.clone());
                        g.len() - 1
                    };
                    let (ma, than) = kich_ban(&yc, n);
                    let than_ra = if yc.phuong_thuc == "HEAD" { String::new() } else { than.clone() };
                    let _ = write!(kn, "HTTP/1.1 {ma} X\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{than_ra}", than_ra.len());
                    let _ = kn.flush();
                }
            });
            Self { cong, yeu_cau, dung }
        }

        pub(crate) fn dia_chi(&self) -> String {
            format!("http://127.0.0.1:{}", self.cong)
        }

        pub(crate) fn so_yeu_cau(&self) -> usize {
            self.yeu_cau.lock().unwrap().len()
        }
    }

    impl Drop for MayChuGia {
        fn drop(&mut self) {
            self.dung.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", self.cong));
        }
    }

    fn doc_yeu_cau(kn: &mut TcpStream) -> Option<YeuCau> {
        kn.set_read_timeout(Some(std::time::Duration::from_secs(10))).ok()?;
        let mut du_lieu = Vec::new();
        let mut buf = [0u8; 8192];
        let het_dau = loop {
            let n = kn.read(&mut buf).ok()?;
            if n == 0 {
                return None;
            }
            du_lieu.extend_from_slice(&buf[..n]);
            if let Some(i) = du_lieu.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
        };
        let dau_chu = String::from_utf8_lossy(&du_lieu[..het_dau]).into_owned();
        let mut dong = dau_chu.lines();
        let mut dau_dong = dong.next()?.split(' ');
        let (phuong_thuc, muc) = (dau_dong.next()?.to_string(), dau_dong.next()?.to_string());
        let dau: Vec<(String, String)> = dong.filter_map(|d| d.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect();
        let dai: usize = dau.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
        let mut than = du_lieu[het_dau..].to_vec();
        while than.len() < dai {
            let n = kn.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            than.extend_from_slice(&buf[..n]);
        }
        let (duong_dan, truy_van) = muc.split_once('?').map_or((muc.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
        Some(YeuCau { phuong_thuc, duong_dan, truy_van, dau, than })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use zeroize::Zeroizing;

    use super::may_chu_gia::{KichBan, MayChuGia};
    use super::*;
    use crate::chuc_nang::scan_canon::core::luu_tru::GCS_ENDPOINT;

    const XML_LOI: &str = "<?xml version=\"1.0\"?><Error><Code>{}</Code><Message>x</Message></Error>";

    fn loi_xml(ma: &str) -> String {
        XML_LOI.replace("{}", ma)
    }

    fn khoa(a: &str, b: &str) -> KhoaTruyCap {
        KhoaTruyCap { access: a.into(), bi_mat: Zeroizing::new(b.into()) }
    }

    fn minio(m: &MayChuGia) -> (DichMay, KhoaTruyCap) {
        (DichMay { endpoint: m.dia_chi(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "quet/2026".into() }, khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO"))
    }

    fn khach(m: &MayChuGia) -> KhachS3 {
        let (d, k) = minio(m);
        KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &d, &k, false).unwrap()
    }

    fn pdf_thu(ten: &str, noi_dung: &[u8]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_s3_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(ten);
        std::fs::write(&p, noi_dung).unwrap();
        p
    }

    /// Vector trong tài liệu AWS ("Authenticating Requests: Using Query Parameters"): GET `test.txt` của
    /// `examplebucket`, 24/05/2013 00:00:00 UTC, hiệu lực 86400 giây.
    #[test]
    fn url_ky_khop_vector_cua_tai_lieu_aws() {
        let cred = Credentials::new("AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY");
        let k = KhachS3::moi(Url::parse("https://s3.amazonaws.com").unwrap(), UrlStyle::VirtualHost, "examplebucket", "us-east-1", cred, "", HAN_TAI).unwrap();
        let luc: jiff::Timestamp = "2013-05-24T00:00:00Z".parse().unwrap();
        let url = k.bucket.get_object(Some(&k.cred), "test.txt").sign_with_time(Duration::from_secs(86400), &luc);
        assert_eq!(url.host_str(), Some("examplebucket.s3.amazonaws.com"));
        assert_eq!(url.path(), "/test.txt");
        let q: std::collections::BTreeMap<_, _> = url.query_pairs().map(|(a, b)| (a.into_owned(), b.into_owned())).collect();
        assert_eq!(q["X-Amz-Algorithm"], "AWS4-HMAC-SHA256");
        assert_eq!(q["X-Amz-Credential"], "AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request");
        assert_eq!(q["X-Amz-Date"], "20130524T000000Z");
        assert_eq!(q["X-Amz-Expires"], "86400");
        assert_eq!(q["X-Amz-SignedHeaders"], "host");
        assert_eq!(q["X-Amz-Signature"], "aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404");
    }

    #[test]
    fn url_put_ky_ca_content_type_va_dung_khoa_doi_tuong() {
        let cred = Credentials::new("AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY");
        let k = KhachS3::moi(Url::parse("https://s3.amazonaws.com").unwrap(), UrlStyle::VirtualHost, "examplebucket", "us-east-1", cred, "/quet/2026", HAN_TAI).unwrap();
        let khoa = k.khoa_doi_tuong("scan_0001.pdf").unwrap();
        assert_eq!(khoa, "quet/2026/scan_0001.pdf");
        let mut a = k.bucket.put_object(Some(&k.cred), &khoa);
        a.headers_mut().insert("content-type", LOAI_PDF);
        let luc: jiff::Timestamp = "2013-05-24T00:00:00Z".parse().unwrap();
        let url = a.sign_with_time(Duration::from_secs(3600), &luc);
        assert_eq!(url.path(), "/quet/2026/scan_0001.pdf");
        let q: std::collections::BTreeMap<_, _> = url.query_pairs().map(|(a, b)| (a.into_owned(), b.into_owned())).collect();
        assert_eq!(q["X-Amz-SignedHeaders"], "content-type;host");
        assert_eq!(q["X-Amz-Signature"].len(), 64);
    }

    #[test]
    fn dau_ra_theo_loai_dich() {
        let k = khoa("a", "b");
        let s3 = KhachS3::tu_cau_hinh(LoaiLuuTru::S3, &DichMay { bucket: "kho-ho-so".into(), ..DichMay::mac_dinh(LoaiLuuTru::S3) }, &k, false).unwrap();
        assert_eq!(s3.bucket.base_url().as_str(), "https://kho-ho-so.s3.ap-southeast-1.amazonaws.com/");
        let cham = KhachS3::tu_cau_hinh(LoaiLuuTru::S3, &DichMay { bucket: "kho.ho.so".into(), ..DichMay::mac_dinh(LoaiLuuTru::S3) }, &k, false).unwrap();
        assert_eq!(cham.bucket.base_url().as_str(), "https://s3.ap-southeast-1.amazonaws.com/kho.ho.so/", "bucket có dấu chấm dùng kiểu đường dẫn");
        let gcs = KhachS3::tu_cau_hinh(LoaiLuuTru::Gcs, &DichMay { bucket: "kho".into(), ..DichMay::mac_dinh(LoaiLuuTru::Gcs) }, &k, false).unwrap();
        assert_eq!(gcs.bucket.base_url().as_str(), format!("{GCS_ENDPOINT}/kho/"));
        assert_eq!(gcs.bucket.region(), "auto");
        let mi = KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &DichMay { endpoint: "http://192.168.1.10:9000".into(), bucket: "kho".into(), ..DichMay::mac_dinh(LoaiLuuTru::MinIo) }, &k, false).unwrap();
        assert_eq!(mi.bucket.base_url().as_str(), "http://192.168.1.10:9000/kho/");
        assert!(matches!(KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &DichMay::mac_dinh(LoaiLuuTru::MinIo), &k, false), Err(LoiS3::CauHinh(_))));
        assert!(matches!(KhachS3::tu_cau_hinh(LoaiLuuTru::OCung, &DichMay::mac_dinh(LoaiLuuTru::OCung), &k, false), Err(LoiS3::CauHinh(_))));
    }

    #[test]
    fn khoa_doi_tuong_khong_cho_ten_nguy_hiem() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let k = khach(&m);
        assert_eq!(k.khoa_doi_tuong("a.pdf").unwrap(), "quet/2026/a.pdf");
        for xau in ["", "..", "a/b.pdf", "a\\b.pdf"] {
            assert!(k.khoa_doi_tuong(xau).is_err(), "{xau:?}");
        }
    }

    #[test]
    fn phan_loai_ma_loi_s3() {
        assert_eq!(phan_loai(200, ""), Ok(()));
        assert_eq!(phan_loai(204, ""), Ok(()));
        assert_eq!(phan_loai(403, &loi_xml("SignatureDoesNotMatch")), Err(LoiS3::SaiKhoa));
        assert_eq!(phan_loai(403, &loi_xml("InvalidAccessKeyId")), Err(LoiS3::SaiKhoa));
        assert_eq!(phan_loai(403, &loi_xml("AccessDenied")), Err(LoiS3::TuChoi));
        assert_eq!(phan_loai(403, ""), Err(LoiS3::TuChoi));
        assert_eq!(phan_loai(404, &loi_xml("NoSuchBucket")), Err(LoiS3::KhongCoBucket));
        assert_eq!(phan_loai(301, &loi_xml("PermanentRedirect")), Err(LoiS3::SaiVung));
        assert_eq!(phan_loai(400, &loi_xml("AuthorizationHeaderMalformed")), Err(LoiS3::SaiVung));
        assert_eq!(phan_loai(403, &loi_xml("RequestTimeTooSkewed")), Err(LoiS3::LechGio));
        assert_eq!(phan_loai(503, &loi_xml("SlowDown")), Err(LoiS3::MayChu(503)));
        assert_eq!(phan_loai(429, ""), Err(LoiS3::MayChu(429)));
        assert_eq!(phan_loai(400, &loi_xml("EntityTooLarge")), Err(LoiS3::Khac(400, "EntityTooLarge".into())));
        assert!(LoiS3::MayChu(500).thu_lai_duoc() && LoiS3::Mang("x".into()).thu_lai_duoc());
        assert!(![LoiS3::SaiKhoa, LoiS3::TuChoi, LoiS3::KhongCoBucket, LoiS3::SaiVung, LoiS3::Tls("x".into())].iter().any(LoiS3::thu_lai_duoc));
    }

    #[test]
    fn thu_lai_chi_voi_loi_tam_thoi_va_toi_da_so_lan() {
        let dem = AtomicUsize::new(0);
        let kq = thu_lai(3, Duration::from_millis(1), || {
            if dem.fetch_add(1, Ordering::SeqCst) < 2 { Err(LoiS3::MayChu(503)) } else { Ok(7) }
        });
        assert_eq!((kq, dem.load(Ordering::SeqCst)), (Ok(7), 3));
        let dem = AtomicUsize::new(0);
        let kq: Result<(), _> = thu_lai(3, Duration::from_millis(1), || {
            dem.fetch_add(1, Ordering::SeqCst);
            Err(LoiS3::Mang("x".into()))
        });
        assert_eq!((kq.is_err(), dem.load(Ordering::SeqCst)), (true, 3), "hết lượt thì trả lỗi cuối");
        let dem = AtomicUsize::new(0);
        let kq: Result<(), _> = thu_lai(3, Duration::from_millis(1), || {
            dem.fetch_add(1, Ordering::SeqCst);
            Err(LoiS3::SaiKhoa)
        });
        assert_eq!((kq, dem.load(Ordering::SeqCst)), (Err(LoiS3::SaiKhoa), 1), "sai khoá không thử lại");
    }

    #[test]
    fn tai_tep_thanh_cong_gui_dung_phuong_thuc_duong_dan_va_noi_dung() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let tep = pdf_thu("scan_0001.pdf", b"%PDF-1.7 noi dung thu");
        let khoa = khach(&m).tai_tep(&tep, 1, Duration::ZERO).unwrap();
        assert_eq!(khoa, "quet/2026/scan_0001.pdf");
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str()), ("PUT", "/kho/quet/2026/scan_0001.pdf"));
        assert_eq!(g[0].than, b"%PDF-1.7 noi dung thu");
        assert_eq!(g[0].dau("content-type"), Some("application/pdf"));
        assert!(g[0].truy_van.contains("X-Amz-Signature=") && g[0].truy_van.contains("X-Amz-Credential=AKIAEXAMPLE"));
        assert!(!g[0].truy_van.contains("SECRET-KHONG-DUOC-LO") && !format!("{:?}", g[0].dau).contains("SECRET-KHONG-DUOC-LO"), "khoá bí mật không đi trên đường truyền");
    }

    #[test]
    fn tai_tep_403_sai_khoa_khong_thu_lai() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, loi_xml("SignatureDoesNotMatch"))));
        let tep = pdf_thu("scan_0002.pdf", b"x");
        assert_eq!(khach(&m).tai_tep(&tep, 3, Duration::from_millis(1)), Err(LoiS3::SaiKhoa));
        assert_eq!(m.so_yeu_cau(), 1);
    }

    #[test]
    fn tai_tep_thieu_bucket_bao_ro_va_khong_thu_lai() {
        let m = MayChuGia::chay(Arc::new(|_, _| (404, loi_xml("NoSuchBucket"))));
        let tep = pdf_thu("scan_0003.pdf", b"x");
        let e = khach(&m).tai_tep(&tep, 3, Duration::from_millis(1)).unwrap_err();
        assert_eq!(e, LoiS3::KhongCoBucket);
        assert!(e.chu().contains("bucket"));
        assert_eq!(m.so_yeu_cau(), 1);
    }

    #[test]
    fn tai_tep_503_roi_thanh_cong_thi_thu_lai_dung_so_lan() {
        let kich_ban: KichBan = Arc::new(|_, n| if n < 2 { (503, loi_xml("SlowDown")) } else { (200, String::new()) });
        let m = MayChuGia::chay(kich_ban);
        let tep = pdf_thu("scan_0004.pdf", b"abc");
        assert!(khach(&m).tai_tep(&tep, SO_LAN_TOI_DA, Duration::from_millis(1)).is_ok());
        assert_eq!(m.so_yeu_cau(), 3);
        let m = MayChuGia::chay(Arc::new(|_, _| (500, String::new())));
        assert_eq!(khach(&m).tai_tep(&tep, SO_LAN_TOI_DA, Duration::from_millis(1)), Err(LoiS3::MayChu(500)));
        assert_eq!(m.so_yeu_cau(), 3);
    }

    #[test]
    fn tai_tep_khong_noi_duoc_may_chu_la_loi_mang() {
        // Cổng vừa đóng: kết nối bị từ chối
        let cong = { MayChuGia::chay(Arc::new(|_, _| (200, String::new()))).cong };
        std::thread::sleep(Duration::from_millis(50));
        let d = DichMay { endpoint: format!("http://127.0.0.1:{cong}"), bucket: "kho".into(), ..DichMay::mac_dinh(LoaiLuuTru::MinIo) };
        let k = KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &d, &khoa("a", "b"), false).unwrap();
        let tep = pdf_thu("scan_0005.pdf", b"x");
        assert!(matches!(k.tai_tep(&tep, 1, Duration::ZERO), Err(LoiS3::Mang(_))));
    }

    #[test]
    fn tai_tep_khong_co_file_la_loi_tep() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let e = khach(&m).tai_tep(Path::new("/khong/co/scan.pdf"), 1, Duration::ZERO).unwrap_err();
        assert!(matches!(e, LoiS3::Tep(_)));
        assert_eq!(m.so_yeu_cau(), 0);
    }

    #[test]
    fn kiem_tra_ghi_roi_xoa_file_thu_duoi_tien_to() {
        let m = MayChuGia::chay(Arc::new(|y, _| (if y.phuong_thuc == "PUT" { 200 } else { 204 }, String::new())));
        let mo_ta = khach(&m).kiem_tra().unwrap();
        assert_eq!(mo_ta, "kho/quet/2026/");
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g.iter().map(|y| y.phuong_thuc.as_str()).collect::<Vec<_>>(), ["PUT", "DELETE"]);
        assert!(g[0].duong_dan.starts_with("/kho/quet/2026/.sohoa-sm-kiem-tra-") && g[0].duong_dan == g[1].duong_dan);
    }

    #[test]
    fn kiem_tra_van_ok_khi_khong_xoa_duoc_va_loi_khi_khong_ghi_duoc() {
        let m = MayChuGia::chay(Arc::new(|y, _| if y.phuong_thuc == "PUT" { (200, String::new()) } else { (403, loi_xml("AccessDenied")) }));
        assert!(khach(&m).kiem_tra().is_ok());
        let m = MayChuGia::chay(Arc::new(|_, _| (403, loi_xml("AccessDenied"))));
        assert_eq!(khach(&m).kiem_tra(), Err(LoiS3::TuChoi));
        let m = MayChuGia::chay(Arc::new(|_, _| (404, loi_xml("NoSuchBucket"))));
        assert_eq!(khach(&m).kiem_tra(), Err(LoiS3::KhongCoBucket));
        assert_eq!(m.so_yeu_cau(), 1, "ghi lỗi thì không gửi lệnh xoá");
    }

    #[test]
    fn redirect_khong_duoc_theo_va_bao_sai_vung() {
        let m = MayChuGia::chay(Arc::new(|_, _| (301, loi_xml("PermanentRedirect"))));
        let tep = pdf_thu("scan_0006.pdf", b"x");
        assert_eq!(khach(&m).tai_tep(&tep, 3, Duration::from_millis(1)), Err(LoiS3::SaiVung));
        assert_eq!(m.so_yeu_cau(), 1);
    }
}
