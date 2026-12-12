//! Máy khách S3 dùng chung cho MinIO, Amazon S3 và Google Cloud Storage (API XML tương thích S3, khoá HMAC).
//!
//! `rusty-s3` chỉ dựng URL ký sẵn SigV4; việc gửi do `ureq` (đã có trong app) làm. Mỗi lần gửi ký URL mới nên thử lại
//! không dính URL hết hạn. Khoá bí mật chỉ đi vào bộ ký, không vào log, thông báo lỗi hay URL hiển thị.

use std::path::Path;
use std::time::Duration;

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use url::Url;

use super::luu_tru::{chuan_hoa_tien_to, kiem_hop_le, kiem_ten_thu_muc, url_endpoint, DichMay, KhoaTruyCap, LoaiLuuTru};

/// URL ký sẵn có hiệu lực chừng này (đủ cho một PDF lớn trên mạng chậm).
const HAN_URL: Duration = Duration::from_secs(3600);
const HAN_NOI: Duration = Duration::from_secs(15);
/// Hết thời gian cho cả một yêu cầu tải PDF.
const HAN_TAI: Duration = Duration::from_secs(900);
/// Hết thời gian cho kiểm tra kết nối (file thử rất nhỏ).
const HAN_KIEM_TRA: Duration = Duration::from_secs(25);
/// Số khoá tối đa mỗi trang liệt kê (S3 chặn ở 1000).
const KHOA_MOI_TRANG: usize = 1000;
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
    /// Khoá đúng nhưng không được truy cập (ghi / đọc) bucket.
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
    /// Đọc / ghi file cục bộ lỗi.
    Tep(String),
}

impl LoiS3 {
    pub fn chu(&self) -> String {
        match self {
            LoiS3::CauHinh(s) => s.clone(),
            LoiS3::SaiKhoa => "Sai khoá truy cập hoặc khoá bí mật (Access key / Secret key).".into(),
            LoiS3::TuChoi => "Khoá đúng nhưng không có quyền truy cập bucket này.".into(),
            LoiS3::KhongCoBucket => "Không có bucket này (kiểm tra tên bucket).".into(),
            LoiS3::SaiVung => "Vùng (region) không khớp với bucket.".into(),
            LoiS3::LechGio => "Đồng hồ máy tính lệch giờ so với máy chủ; chỉnh lại giờ rồi thử lại.".into(),
            LoiS3::Mang(s) => format!("Không kết nối được mạng: {s}"),
            LoiS3::Tls(s) => format!("Lỗi chứng chỉ bảo mật (TLS): {s}"),
            LoiS3::MayChu(m) => format!("Máy chủ lưu trữ báo lỗi (HTTP {m}); thử lại sau."),
            LoiS3::Khac(m, s) if s.is_empty() => format!("Máy chủ lưu trữ từ chối (HTTP {m})."),
            LoiS3::Khac(m, s) => format!("Máy chủ lưu trữ từ chối (HTTP {m}): {s}"),
            LoiS3::Tep(s) => format!("Lỗi file trên máy: {s}"),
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

/// Một đối tượng trong bucket (từ danh sách `ListObjectsV2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoiTuong {
    /// Khoá đầy đủ trong bucket (kể cả tiền tố).
    pub khoa: String,
    pub kich_thuoc: u64,
    /// Bỏ dấu nháy kép bao quanh; rỗng nếu máy chủ không trả.
    pub etag: String,
    pub sua_luc: String,
}

/// Một trang kết quả liệt kê: các đối tượng và mã để lấy trang kế (nếu danh sách còn tiếp).
#[derive(Debug, Default, PartialEq, Eq)]
struct TrangDanhSach {
    doi_tuong: Vec<DoiTuong>,
    /// Thư mục con (`CommonPrefixes`, khoá đầy đủ kết thúc bằng `/`); chỉ có khi liệt kê với dấu phân cách.
    thu_muc: Vec<String>,
    trang_ke: Option<String>,
}

/// Một trang nội dung của một thư mục trong bucket (xem `KhachS3::liet_ke_muc`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TrangMuc {
    /// Tên thư mục con (không có tiền tố cha, không có `/` cuối).
    pub thu_muc: Vec<String>,
    /// Đối tượng ngay cấp thư mục (khoá đầy đủ).
    pub doi_tuong: Vec<DoiTuong>,
    /// Mã để lấy trang kế; `None` = hết.
    pub trang_ke: Option<String>,
}

/// Đọc thân XML `ListBucketResult`. Chỉ nhận các thẻ cần dùng; thẻ lạ bỏ qua.
fn doc_trang_danh_sach(xml: &str) -> Result<TrangDanhSach, LoiS3> {
    use quick_xml::events::Event;
    let hong = |e: String| LoiS3::Khac(200, format!("danh sách đối tượng không đọc được: {e}"));
    let mut r = quick_xml::Reader::from_str(xml);
    let mut ngan: Vec<String> = Vec::new();
    let mut chu = String::new();
    let mut hien: Option<DoiTuong> = None;
    let mut kq = TrangDanhSach::default();
    let (mut bi_cat, mut token, mut thay_goc) = (false, String::new(), false);
    let mut tien_to_con: Option<String> = None;
    loop {
        let truoc = r.buffer_position() as usize;
        let ev = r.read_event().map_err(|e| hong(e.to_string()))?;
        let sau = r.buffer_position() as usize;
        match ev {
            Event::Start(e) => {
                let ten = e.name().as_ref().to_string();
                if ngan.is_empty() {
                    thay_goc = ten == "ListBucketResult";
                }
                if ten == "Contents" && ngan.len() == 1 {
                    hien = Some(DoiTuong { khoa: String::new(), kich_thuoc: 0, etag: String::new(), sua_luc: String::new() });
                }
                chu.clear();
                ngan.push(ten);
            }
            Event::Text(_) => chu.push_str(&xml[truoc..sau]),
            Event::GeneralRef(e) => {
                let ten = e.as_ref().to_string();
                match ten.as_str() {
                    "amp" => chu.push('&'),
                    "lt" => chu.push('<'),
                    "gt" => chu.push('>'),
                    "quot" => chu.push('"'),
                    "apos" => chu.push('\''),
                    _ => {
                        let so = ten.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| ten.strip_prefix('#').map(|d| d.parse::<u32>()));
                        match so.and_then(|x| x.ok()).and_then(char::from_u32) {
                            Some(c) => chu.push(c),
                            None => return Err(hong(format!("thực thể lạ &{ten};"))),
                        }
                    }
                }
            }
            Event::End(_) => {
                let ten = ngan.pop().ok_or_else(|| hong("thẻ đóng thừa".into()))?;
                match (ngan.len(), ten.as_str()) {
                    (2, "Key") => {
                        if let Some(d) = hien.as_mut() {
                            d.khoa = std::mem::take(&mut chu);
                        }
                    }
                    (2, "Size") => {
                        if let Some(d) = hien.as_mut() {
                            d.kich_thuoc = chu.trim().parse().unwrap_or(0);
                        }
                    }
                    (2, "ETag") => {
                        if let Some(d) = hien.as_mut() {
                            d.etag = chu.trim().trim_matches('"').to_string();
                        }
                    }
                    (2, "LastModified") => {
                        if let Some(d) = hien.as_mut() {
                            d.sua_luc = chu.trim().to_string();
                        }
                    }
                    (1, "Contents") => {
                        if let Some(d) = hien.take().filter(|d| !d.khoa.is_empty()) {
                            kq.doi_tuong.push(d);
                        }
                    }
                    (2, "Prefix") if ngan.get(1).is_some_and(|t| t == "CommonPrefixes") => tien_to_con = Some(chu.trim().to_string()),
                    (1, "CommonPrefixes") => {
                        if let Some(p) = tien_to_con.take().filter(|p| !p.is_empty()) {
                            kq.thu_muc.push(p);
                        }
                    }
                    (1, "IsTruncated") => bi_cat = chu.trim().eq_ignore_ascii_case("true"),
                    (1, "NextContinuationToken") => token = chu.trim().to_string(),
                    _ => {}
                }
                chu.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !ngan.is_empty() || !thay_goc {
        return Err(hong("không phải kết quả ListBucketResult".into()));
    }
    // Máy chủ báo còn tiếp mà không có mã trang kế thì dừng ở đây, tránh lặp vô hạn
    kq.trang_ke = (bi_cat && !token.is_empty()).then_some(token);
    Ok(kq)
}

pub struct KhachS3 {
    bucket: Bucket,
    cred: Credentials,
    /// Google Cloud Storage bằng service account: file khoá JSON → token OAuth gửi ở header (URL không ký HMAC).
    sa: Option<String>,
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
        Ok(Self { bucket: b, cred, sa: None, tien_to: chuan_hoa_tien_to(tien_to), agent: tao_agent(han) })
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
        let mut kh = Self::moi(endpoint, kieu, bucket, &vung, Credentials::new(k.access.trim(), k.bi_mat.trim()), &d.tien_to, if kiem_tra { HAN_KIEM_TRA } else { HAN_TAI })?;
        if loai == LoaiLuuTru::Gcs {
            kh.sa = k.file_sa().map(str::to_string);
        }
        Ok(kh)
    }

    /// Khoá ký URL: HMAC; service account thì để URL trần (xác thực bằng header).
    fn cr(&self) -> Option<&Credentials> {
        if self.sa.is_some() { None } else { Some(&self.cred) }
    }

    /// Thêm header `Authorization: Bearer` khi dùng service account.
    fn ky<B>(&self, rb: ureq::RequestBuilder<B>) -> Result<ureq::RequestBuilder<B>, LoiS3> {
        match &self.sa {
            Some(f) => Ok(rb.header("authorization", &format!("Bearer {}", token_gcs(f)?.0))),
            None => Ok(rb),
        }
    }

    /// Khoá đối tượng của file `ten` (tên file đơn, không có dấu `/`).
    pub fn khoa_doi_tuong(&self, ten: &str) -> Result<String, LoiS3> {
        if ten.is_empty() || ten.contains(['/', '\\']) || ten == "." || ten == ".." {
            return Err(LoiS3::CauHinh(format!("Tên file không hợp lệ để tải lên: {ten}")));
        }
        Ok(format!("{}{ten}", self.tien_to))
    }

    /// Tiền tố đã chuẩn hoá của máy khách: rỗng hoặc "a/b/".
    pub fn tien_to(&self) -> &str {
        &self.tien_to
    }

    /// Một lần lấy trang danh sách (không thử lại). `token` là mã trang kế của lần trước.
    fn lay_trang(&self, token: Option<&str>) -> Result<TrangDanhSach, LoiS3> {
        self.lay_trang_voi(&self.tien_to, false, token)
    }

    /// Như `lay_trang` nhưng với tiền tố tuỳ ý; `chia_thu_muc` bật thì gom khoá theo dấu `/` (thư mục con ở `thu_muc`).
    fn lay_trang_voi(&self, tien_to: &str, chia_thu_muc: bool, token: Option<&str>) -> Result<TrangDanhSach, LoiS3> {
        // Khoá rỗng: URL gốc của bucket. Các tham số truy vấn của ListObjectsV2 gắn vào bản ký chung của rusty-s3
        let mut hanh_dong = self.bucket.get_object(self.cr(), "");
        {
            let q = hanh_dong.query_mut();
            q.insert("list-type", "2");
            q.insert("max-keys", KHOA_MOI_TRANG.to_string());
            if !tien_to.is_empty() {
                q.insert("prefix", tien_to.to_string());
            }
            if chia_thu_muc {
                q.insert("delimiter", "/");
            }
            if let Some(t) = token {
                q.insert("continuation-token", t.to_string());
            }
        }
        let url = hanh_dong.sign(HAN_URL);
        match self.ky(self.agent.get(url.as_str()))?.call() {
            Ok(mut r) => {
                let trang_thai = r.status().as_u16();
                if !(200..300).contains(&trang_thai) {
                    let than = r.body_mut().read_to_string().unwrap_or_default();
                    return Err(phan_loai(trang_thai, &than.chars().take(2048).collect::<String>()).err().unwrap_or(LoiS3::Khac(trang_thai, String::new())));
                }
                let than = r.body_mut().read_to_string().map_err(|e| LoiS3::Mang(format!("đọc danh sách bị ngắt ({e})")))?;
                doc_trang_danh_sach(&than)
            }
            Err(e) => Err(tu_ureq(&e)),
        }
    }

    /// Một trang nội dung của một "thư mục" (tiền tố `tien_to`): thư mục con và đối tượng ngay cấp đó, tối đa 1000 mục.
    /// `token` là mã trang kế của lần trước. Thử lại lỗi tạm thời.
    pub fn liet_ke_muc(&self, tien_to: &str, token: Option<&str>, toi_da: u32, nghi: Duration) -> Result<TrangMuc, LoiS3> {
        let tien_to = chuan_hoa_tien_to(tien_to);
        let trang = thu_lai(toi_da, nghi, || self.lay_trang_voi(&tien_to, true, token))?;
        let thu_muc = trang.thu_muc.iter().filter_map(|p| p.strip_prefix(tien_to.as_str())).map(|p| p.trim_end_matches('/').to_string()).filter(|p| !p.is_empty() && !p.contains('/')).collect();
        // Khoá trùng tiền tố là "thư mục giả" do công cụ tạo; không phải đối tượng cần hiện
        let doi_tuong = trang.doi_tuong.into_iter().filter(|d| d.khoa != tien_to && !d.khoa.ends_with('/')).collect();
        Ok(TrangMuc { thu_muc, doi_tuong, trang_ke: trang.trang_ke })
    }

    /// Liệt kê đối tượng dưới tiền tố (mọi cấp thư mục con), theo từng trang 1000 khoá; chỉ giữ đối tượng mà `giu`
    /// nhận để bộ nhớ không phình với bucket lớn. Mỗi trang thử lại lỗi tạm thời.
    pub fn liet_ke(&self, toi_da: u32, nghi: Duration, giu: &dyn Fn(&DoiTuong) -> bool) -> Result<Vec<DoiTuong>, LoiS3> {
        let mut ra = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let trang = thu_lai(toi_da, nghi, || self.lay_trang(token.as_deref()))?;
            ra.extend(trang.doi_tuong.into_iter().filter(|d| giu(d)));
            match trang.trang_ke {
                Some(t) if token.as_deref() != Some(t.as_str()) => token = Some(t),
                _ => return Ok(ra),
            }
        }
    }

    /// Một lần tải đối tượng `khoa` về `dich` qua file tạm `<dich>.tai` rồi đổi tên: rớt mạng giữa chừng không để lại
    /// file dở ở `dich`. Trả số byte đã ghi.
    fn tai_mot_lan(&self, khoa: &str, dich: &Path) -> Result<u64, LoiS3> {
        let loi_tep = |e: std::io::Error| LoiS3::Tep(format!("{}: {}", dich.display(), e));
        if let Some(cha) = dich.parent() {
            std::fs::create_dir_all(cha).map_err(loi_tep)?;
        }
        let mut ten_tam = dich.as_os_str().to_owned();
        ten_tam.push(".tai");
        let tam = std::path::PathBuf::from(ten_tam);
        let url = self.bucket.get_object(self.cr(), khoa).sign(HAN_URL);
        let mut r = self.ky(self.agent.get(url.as_str()))?.call().map_err(|e| tu_ureq(&e))?;
        let trang_thai = r.status().as_u16();
        if !(200..300).contains(&trang_thai) {
            let than = r.body_mut().read_to_string().unwrap_or_default();
            return Err(phan_loai(trang_thai, &than.chars().take(2048).collect::<String>()).err().unwrap_or(LoiS3::Khac(trang_thai, String::new())));
        }
        let du_kien: Option<u64> = r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
        let ket = (|| -> Result<u64, LoiS3> {
            let mut file = std::fs::File::create(&tam).map_err(loi_tep)?;
            let n = std::io::copy(&mut r.body_mut().as_reader(), &mut file).map_err(|_| LoiS3::Mang("kết nối bị ngắt khi đang tải".into()))?;
            if du_kien.is_some_and(|d| d != n) {
                return Err(LoiS3::Mang("kết nối bị ngắt khi đang tải".into()));
            }
            file.sync_all().map_err(loi_tep)?;
            drop(file);
            std::fs::rename(&tam, dich).map_err(loi_tep)?;
            Ok(n)
        })();
        if ket.is_err() {
            let _ = std::fs::remove_file(&tam);
        }
        ket
    }

    /// Tải đối tượng `khoa` về `dich`, thử lại lỗi tạm thời (kể cả đứt giữa chừng). Trả số byte.
    pub fn tai_ve(&self, khoa: &str, dich: &Path, toi_da: u32, nghi: Duration) -> Result<u64, LoiS3> {
        thu_lai(toi_da, nghi, || self.tai_mot_lan(khoa, dich))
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
    fn gui_tep(&self, tep: &Path, khoa: &str, loai: &str) -> Result<(), LoiS3> {
        let file = std::fs::File::open(tep).map_err(|e| LoiS3::Tep(format!("{}: {}", tep.display(), e)))?;
        let mut hanh_dong = self.bucket.put_object(self.cr(), khoa);
        hanh_dong.headers_mut().insert("content-type", loai.to_string());
        let url = hanh_dong.sign(HAN_URL);
        self.doc_phan_hoi(self.ky(self.agent.put(url.as_str()).header("content-type", loai))?.send(file))
    }

    /// Tải `tep` lên `{tiền tố}{tên file}`, thử lại lỗi tạm thời.
    pub fn tai_tep(&self, tep: &Path, toi_da: u32, nghi: Duration) -> Result<String, LoiS3> {
        let ten = tep.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        self.tai_tep_ten(tep, ten, LOAI_PDF, toi_da, nghi)
    }

    /// Tải `tep` lên `{tiền tố}{ten}` (tên đối tượng khác tên file trên máy), kiểu nội dung `loai`, thử lại lỗi tạm thời.
    pub fn tai_tep_ten(&self, tep: &Path, ten: &str, loai: &str, toi_da: u32, nghi: Duration) -> Result<String, LoiS3> {
        let khoa = self.khoa_doi_tuong(ten)?;
        thu_lai(toi_da, nghi, || self.gui_tep(tep, &khoa, loai))?;
        Ok(khoa)
    }

    fn gui_nho(&self, khoa: &str, than: &[u8]) -> Result<(), LoiS3> {
        self.gui_nho_loai(khoa, than, "text/plain")
    }

    fn gui_nho_loai(&self, khoa: &str, than: &[u8], loai: &str) -> Result<(), LoiS3> {
        let mut hanh_dong = self.bucket.put_object(self.cr(), khoa);
        hanh_dong.headers_mut().insert("content-type", loai.to_string());
        let url = hanh_dong.sign(HAN_URL);
        self.doc_phan_hoi(self.ky(self.agent.put(url.as_str()).header("content-type", loai))?.send(than))
    }

    fn xoa_khoa(&self, khoa: &str) -> Result<(), LoiS3> {
        let url = self.bucket.delete_object(self.cr(), khoa).sign(HAN_URL);
        self.doc_phan_hoi(self.ky(self.agent.delete(url.as_str()))?.call())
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

impl KhachS3 {
    /// Tạo thư mục con `ten` (một cấp) dưới tiền tố của máy khách bằng đối tượng đánh dấu rỗng `<tiền tố><ten>/`: MinIO /
    /// RustFS và các trình duyệt bucket thấy ngay thư mục dù chưa có file. Trả khoá đối tượng đã tạo. Thử lại lỗi tạm thời.
    pub fn tao_thu_muc(&self, ten: &str) -> Result<String, LoiS3> {
        let ten = kiem_ten_thu_muc(ten).map_err(LoiS3::CauHinh)?;
        let khoa = format!("{}{ten}/", self.tien_to);
        thu_lai(SO_LAN_TOI_DA, NGHI_THU_LAI, || self.gui_nho_loai(&khoa, b"", "application/x-directory"))?;
        Ok(khoa)
    }

    /// Kiểm quyền ghi vào tiền tố của máy khách: ghi rồi xoá đối tượng nhỏ `.sohoa-sm-kiem-tra-ghi`. Ghi không được thì báo
    /// lỗi; xoá không được vẫn coi là ghi được (khoá chỉ có quyền ghi thường không có quyền xoá).
    pub fn kiem_quyen_ghi(&self) -> Result<(), LoiS3> {
        let khoa = self.khoa_doi_tuong(TEN_FILE_KIEM_GHI)?;
        thu_lai(SO_LAN_TOI_DA, NGHI_THU_LAI, || self.gui_nho(&khoa, b"sohoa-sm kiem tra quyen ghi"))?;
        let _ = self.xoa_khoa(&khoa);
        Ok(())
    }
}

/// Token OAuth (quyền đọc + ghi Cloud Storage) và mã dự án từ file khoá service account; token nhớ ~50 phút.
fn token_gcs(file_khoa: &str) -> Result<(String, String), LoiS3> {
    crate::chuc_nang::boc_tach::core::sheet::token_sa(file_khoa, "https://www.googleapis.com/auth/devstorage.read_write").map_err(LoiS3::CauHinh)
}

/// Tên đối tượng thử khi kiểm quyền ghi vào nơi lưu.
pub const TEN_FILE_KIEM_GHI: &str = ".sohoa-sm-kiem-tra-ghi";

/// Địa chỉ gốc của máy chủ dùng để liệt kê bucket và dò vùng của Amazon S3 (vùng `us-east-1` nhận mọi yêu cầu cấp tài khoản).
pub const ENDPOINT_S3_GOC: &str = "https://s3.us-east-1.amazonaws.com";

/// Tên bucket trong thân `ListAllMyBucketsResult`.
fn doc_ds_bucket(xml: &str) -> Result<Vec<String>, LoiS3> {
    use quick_xml::events::Event;
    let hong = |e: String| LoiS3::Khac(200, format!("danh sách bucket không đọc được: {e}"));
    let mut r = quick_xml::Reader::from_str(xml);
    let mut ngan: Vec<String> = Vec::new();
    let mut chu = String::new();
    let (mut ra, mut thay_goc) = (Vec::new(), false);
    loop {
        let truoc = r.buffer_position() as usize;
        let ev = r.read_event().map_err(|e| hong(e.to_string()))?;
        let sau = r.buffer_position() as usize;
        match ev {
            Event::Start(e) => {
                let ten = e.name().as_ref().to_string();
                if ngan.is_empty() {
                    thay_goc = ten == "ListAllMyBucketsResult";
                }
                chu.clear();
                ngan.push(ten);
            }
            Event::Text(_) => chu.push_str(&xml[truoc..sau]),
            Event::End(_) => {
                let ten = ngan.pop().ok_or_else(|| hong("thẻ đóng thừa".into()))?;
                if ten == "Name" && ngan.last().is_some_and(|t| t == "Bucket") && !chu.trim().is_empty() {
                    ra.push(chu.trim().to_string());
                }
                chu.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !ngan.is_empty() || !thay_goc {
        return Err(hong("không phải kết quả ListAllMyBucketsResult".into()));
    }
    ra.sort();
    Ok(ra)
}

/// Liệt kê bucket của tài khoản (`ListBuckets`) ở máy chủ `endpoint`, ký theo `vung`.
pub fn liet_ke_bucket(endpoint: &Url, vung: &str, k: &KhoaTruyCap) -> Result<Vec<String>, LoiS3> {
    // Service account (Google Cloud): XML API nhận token OAuth + mã dự án trong header thay chữ ký HMAC
    if let Some(f) = k.file_sa() {
        let (tk, du_an) = token_gcs(f)?;
        let mut r = tao_agent(HAN_KIEM_TRA).get(endpoint.as_str()).header("authorization", &format!("Bearer {tk}")).header("x-goog-project-id", &du_an).call().map_err(|e| tu_ureq(&e))?;
        let trang_thai = r.status().as_u16();
        let than = r.body_mut().read_to_string().map_err(|e| LoiS3::Mang(format!("đọc danh sách bucket bị ngắt ({e})")))?;
        phan_loai(trang_thai, &than.chars().take(65536).collect::<String>())?;
        return doc_ds_bucket(&than);
    }
    // ListBuckets là GET vào gốc máy chủ. Khoá ".." của bucket kiểu đường dẫn được url gộp thành chính gốc đó
    // (xem tài liệu `rusty_s3::Bucket`), nhờ vậy dùng bộ ký sẵn có mà không cần thêm phụ thuộc.
    let b = Bucket::new(endpoint.clone(), UrlStyle::Path, "goc".to_string(), vung.to_string()).map_err(|_| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?;
    let cred = Credentials::new(k.access.trim(), k.bi_mat.trim());
    let url = b.get_object(Some(&cred), "..").sign(HAN_URL);
    let mut r = tao_agent(HAN_KIEM_TRA).get(url.as_str()).call().map_err(|e| tu_ureq(&e))?;
    let trang_thai = r.status().as_u16();
    let than = r.body_mut().read_to_string().map_err(|e| LoiS3::Mang(format!("đọc danh sách bucket bị ngắt ({e})")))?;
    phan_loai(trang_thai, &than.chars().take(65536).collect::<String>())?;
    doc_ds_bucket(&than)
}

/// Vùng thật của `bucket` Amazon S3: gửi HEAD tới `endpoint` (kiểu đường dẫn) và đọc header `x-amz-bucket-region` — máy
/// chủ trả header này cả khi báo chuyển vùng (301), từ chối (403) hay thành công. Không có header mà thành công thì
/// `us-east-1`.
pub fn do_vung(endpoint: &Url, bucket: &str, k: &KhoaTruyCap) -> Result<String, LoiS3> {
    use rusty_s3::actions::HeadBucket;
    let b = Bucket::new(endpoint.clone(), UrlStyle::Path, bucket.to_string(), "us-east-1").map_err(|_| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?;
    let cred = Credentials::new(k.access.trim(), k.bi_mat.trim());
    let url = HeadBucket::new(&b, Some(&cred)).sign(HAN_URL);
    let r = tao_agent(HAN_KIEM_TRA).head(url.as_str()).call().map_err(|e| tu_ureq(&e))?;
    let vung = r.headers().get("x-amz-bucket-region").and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    if let Some(v) = vung {
        return Ok(v);
    }
    let trang_thai = r.status().as_u16();
    phan_loai(trang_thai, "")?;
    Ok("us-east-1".into())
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
            Self::chay_khai_thieu(kich_ban, 0)
        }

        /// Như `chay` nhưng khai `Content-Length` lớn hơn thân thật `thieu` byte ở phản hồi 2xx: máy khách thấy
        /// kết nối đứt giữa chừng.
        pub(crate) fn chay_khai_thieu(kich_ban: KichBan, thieu: usize) -> Self {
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
                    let (dau_them, than) = tach_dau_them(&than);
                    let than_ra = if yc.phuong_thuc == "HEAD" { String::new() } else { than.clone() };
                    let dai = than_ra.len() + if (200..300).contains(&ma) { thieu } else { 0 };
                    let _ = write!(kn, "HTTP/1.1 {ma} X\r\nContent-Type: application/xml\r\nContent-Length: {dai}\r\n{dau_them}Connection: close\r\n\r\n{than_ra}");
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

    /// Thân kịch bản có thể mở đầu bằng các dòng `@dau Tên: giá trị` (header phản hồi thêm); tách chúng ra khỏi thân.
    fn tach_dau_them(than: &str) -> (String, String) {
        let (mut dau, mut con) = (String::new(), than);
        while let Some(sau) = con.strip_prefix("@dau ") {
            let (dong, tiep) = sau.split_once('\n').unwrap_or((sau, ""));
            dau.push_str(&format!("{dong}\r\n"));
            con = tiep;
        }
        (dau, con.to_string())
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
    use crate::chung::luu_tru_s3::luu_tru::GCS_ENDPOINT;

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

    fn trang_xml(khoa: &[(&str, u64, &str)], tiep: Option<&str>) -> String {
        let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>kho</Name><Prefix>quet/2026/</Prefix>");
        for (k, n, e) in khoa {
            x.push_str(&format!("<Contents><Key>{k}</Key><LastModified>2026-12-01T01:02:03.000Z</LastModified><ETag>&quot;{e}&quot;</ETag><Size>{n}</Size><StorageClass>STANDARD</StorageClass></Contents>"));
        }
        match tiep {
            Some(t) => x.push_str(&format!("<IsTruncated>true</IsTruncated><NextContinuationToken>{t}</NextContinuationToken>")),
            None => x.push_str("<IsTruncated>false</IsTruncated>"),
        }
        x.push_str("</ListBucketResult>");
        x
    }

    fn thu_muc_thu(ten: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_s3_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn la_pdf(d: &DoiTuong) -> bool {
        d.khoa.to_lowercase().ends_with(".pdf")
    }

    #[test]
    fn doc_trang_danh_sach_lay_khoa_kich_thuoc_etag_va_thuc_the() {
        let x = trang_xml(&[("quet/2026/a &amp; b.pdf", 12, "abc123"), ("quet/2026/ket_qua/x.xlsx", 5, "d")], Some("TOKEN-2"));
        let t = doc_trang_danh_sach(&x).unwrap();
        assert_eq!(t.doi_tuong.len(), 2);
        assert_eq!(t.doi_tuong[0], DoiTuong { khoa: "quet/2026/a & b.pdf".into(), kich_thuoc: 12, etag: "abc123".into(), sua_luc: "2026-12-01T01:02:03.000Z".into() });
        assert_eq!(t.trang_ke.as_deref(), Some("TOKEN-2"));
        assert_eq!(doc_trang_danh_sach(&trang_xml(&[], None)).unwrap(), TrangDanhSach::default());
        assert!(doc_trang_danh_sach("<html>khong phai</html>").is_err());
        assert!(doc_trang_danh_sach("<ListBucketResult><Contents>").is_err());
    }

    #[test]
    fn liet_ke_hai_trang_dung_tham_so_va_loc_pdf() {
        let kich_ban: KichBan = Arc::new(|y, n| {
            let tt = y.truy_van.clone();
            if n == 0 {
                assert!(!tt.contains("continuation-token"), "{tt}");
                (200, trang_xml(&[("quet/2026/a.pdf", 10, "e1"), ("quet/2026/ghi_chu.txt", 3, "e2")], Some("TOK+/=")))
            } else {
                assert!(tt.contains("continuation-token=TOK%2B%2F%3D"), "{tt}");
                (200, trang_xml(&[("quet/2026/con/B.PDF", 20, "e3")], None))
            }
        });
        let m = MayChuGia::chay(kich_ban);
        let ds = khach(&m).liet_ke(1, Duration::ZERO, &la_pdf).unwrap();
        assert_eq!(ds.iter().map(|d| d.khoa.as_str()).collect::<Vec<_>>(), ["quet/2026/a.pdf", "quet/2026/con/B.PDF"]);
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str()), ("GET", "/kho/"));
        assert!(g[0].truy_van.contains("list-type=2") && g[0].truy_van.contains("prefix=quet%2F2026%2F") && g[0].truy_van.contains("X-Amz-Signature="), "{}", g[0].truy_van);
        assert!(!g[0].truy_van.contains("SECRET-KHONG-DUOC-LO"));
    }

    #[test]
    fn liet_ke_khong_lap_vo_han_khi_may_chu_tra_lai_cung_ma_trang() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, trang_xml(&[("quet/2026/a.pdf", 1, "e")], Some("MAI-MOT")))));
        let ds = khach(&m).liet_ke(1, Duration::ZERO, &|_| true).unwrap();
        assert!(ds.len() <= 2 && m.so_yeu_cau() <= 2);
    }

    #[test]
    fn liet_ke_phan_loai_loi() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, loi_xml("SignatureDoesNotMatch"))));
        assert_eq!(khach(&m).liet_ke(3, Duration::from_millis(1), &|_| true), Err(LoiS3::SaiKhoa));
        assert_eq!(m.so_yeu_cau(), 1);
        let m = MayChuGia::chay(Arc::new(|_, _| (404, loi_xml("NoSuchBucket"))));
        assert_eq!(khach(&m).liet_ke(3, Duration::from_millis(1), &|_| true), Err(LoiS3::KhongCoBucket));
        let m = MayChuGia::chay(Arc::new(|_, n| if n == 0 { (503, loi_xml("SlowDown")) } else { (200, trang_xml(&[("quet/2026/a.pdf", 1, "e")], None)) }));
        assert_eq!(khach(&m).liet_ke(3, Duration::from_millis(1), &|_| true).unwrap().len(), 1);
        assert_eq!(m.so_yeu_cau(), 2, "503 thử lại");
    }

    #[test]
    fn tai_ve_ghi_dung_noi_dung_va_khong_de_file_tam() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, "%PDF-1.7 noi dung ve may".to_string())));
        let d = thu_muc_thu("tai_ve");
        let dich = d.join("con/a.pdf");
        let n = khach(&m).tai_ve("quet/2026/con/a.pdf", &dich, 1, Duration::ZERO).unwrap();
        assert_eq!(n, 24);
        assert_eq!(std::fs::read(&dich).unwrap(), b"%PDF-1.7 noi dung ve may");
        assert!(!d.join("con/a.pdf.tai").exists());
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str()), ("GET", "/kho/quet/2026/con/a.pdf"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tai_ve_dut_giua_chung_khong_de_file_do_va_khong_de_file_cu() {
        let m = MayChuGia::chay_khai_thieu(Arc::new(|_, _| (200, "NOI-DUNG-MOI".to_string())), 50);
        let d = thu_muc_thu("tai_dut");
        let dich = d.join("a.pdf");
        std::fs::write(&dich, b"CU").unwrap();
        let e = khach(&m).tai_ve("quet/2026/a.pdf", &dich, 2, Duration::from_millis(1)).unwrap_err();
        assert!(matches!(e, LoiS3::Mang(_)), "{e:?}");
        assert_eq!(std::fs::read(&dich).unwrap(), b"CU", "bản cũ còn nguyên");
        assert!(!d.join("a.pdf.tai").exists(), "không để file tạm");
        assert_eq!(m.so_yeu_cau(), 2, "lỗi mạng được thử lại");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tai_ve_loi_may_chu_khong_tao_file() {
        let d = thu_muc_thu("tai_loi");
        let dich = d.join("a.pdf");
        let m = MayChuGia::chay(Arc::new(|_, _| (403, loi_xml("SignatureDoesNotMatch"))));
        assert_eq!(khach(&m).tai_ve("quet/2026/a.pdf", &dich, 3, Duration::from_millis(1)), Err(LoiS3::SaiKhoa));
        assert_eq!(m.so_yeu_cau(), 1);
        let m = MayChuGia::chay(Arc::new(|_, _| (404, loi_xml("NoSuchKey"))));
        assert!(matches!(khach(&m).tai_ve("quet/2026/a.pdf", &dich, 1, Duration::ZERO), Err(LoiS3::KhongCoBucket | LoiS3::Khac(..))));
        assert!(!dich.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    fn xml_bucket(ten: &[&str]) -> String {
        let ds: String = ten.iter().map(|t| format!("<Bucket><Name>{t}</Name><CreationDate>2026-01-01T00:00:00.000Z</CreationDate></Bucket>")).collect();
        format!("<?xml version=\"1.0\"?><ListAllMyBucketsResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Owner><ID>x</ID><DisplayName>chu</DisplayName></Owner><Buckets>{ds}</Buckets></ListAllMyBucketsResult>")
    }

    #[test]
    fn liet_ke_bucket_doc_ten_va_ky_yeu_cau_goc_khong_lo_khoa() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, xml_bucket(&["zeta", "alpha"]))));
        let k = khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO");
        let ds = liet_ke_bucket(&Url::parse(&m.dia_chi()).unwrap(), "us-east-1", &k).unwrap();
        assert_eq!(ds, ["alpha", "zeta"]);
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str()), ("GET", "/"));
        assert!(g[0].truy_van.contains("X-Amz-Signature") && !g[0].truy_van.contains("SECRET-KHONG-DUOC-LO"));
    }

    #[test]
    fn liet_ke_bucket_phan_loai_loi() {
        let k = khoa("AKIAEXAMPLE", "bi-mat");
        let thu = |ma: u16, code: &'static str| {
            let m = MayChuGia::chay(Arc::new(move |_, _| (ma, loi_xml(code))));
            liet_ke_bucket(&Url::parse(&m.dia_chi()).unwrap(), "us-east-1", &k)
        };
        assert_eq!(thu(403, "InvalidAccessKeyId"), Err(LoiS3::SaiKhoa));
        assert_eq!(thu(403, "AccessDenied"), Err(LoiS3::TuChoi));
        assert_eq!(thu(403, "RequestTimeTooSkewed"), Err(LoiS3::LechGio));
        let m = MayChuGia::chay(Arc::new(|_, _| (200, "<html>khong phai xml s3</html>".into())));
        assert!(matches!(liet_ke_bucket(&Url::parse(&m.dia_chi()).unwrap(), "us-east-1", &k), Err(LoiS3::Khac(..))));
    }

    #[test]
    fn liet_ke_muc_dung_delimiter_va_tach_thu_muc_con_khoi_tep() {
        let xml = "<?xml version=\"1.0\"?><ListBucketResult><Name>kho</Name><Prefix>quet/</Prefix><Delimiter>/</Delimiter><IsTruncated>true</IsTruncated><NextContinuationToken>TRANG-2</NextContinuationToken>\
            <Contents><Key>quet/</Key><Size>0</Size></Contents>\
            <Contents><Key>quet/a.pdf</Key><ETag>&quot;e1&quot;</ETag><Size>10</Size></Contents>\
            <CommonPrefixes><Prefix>quet/2025/</Prefix></CommonPrefixes><CommonPrefixes><Prefix>quet/2026/</Prefix></CommonPrefixes></ListBucketResult>";
        let m = MayChuGia::chay(Arc::new(move |_, _| (200, xml.to_string())));
        let t = khach(&m).liet_ke_muc("/quet", None, 1, Duration::ZERO).unwrap();
        assert_eq!(t.thu_muc, ["2025", "2026"]);
        assert_eq!(t.doi_tuong.iter().map(|d| d.khoa.as_str()).collect::<Vec<_>>(), ["quet/a.pdf"], "bỏ khoá thư mục giả");
        assert_eq!(t.trang_ke.as_deref(), Some("TRANG-2"));
        let q = m.yeu_cau.lock().unwrap()[0].truy_van.clone();
        assert!(q.contains("delimiter=%2F") && q.contains("prefix=quet%2F") && q.contains("list-type=2"), "{q}");
        assert!(!q.contains("continuation-token"));
        khach(&m).liet_ke_muc("quet", Some("TRANG-2"), 1, Duration::ZERO).unwrap();
        assert!(m.yeu_cau.lock().unwrap()[1].truy_van.contains("continuation-token=TRANG-2"));
    }

    #[test]
    fn do_vung_doc_header_bucket_region_ke_ca_khi_chuyen_vung_hoac_tu_choi() {
        let k = khoa("AKIAEXAMPLE", "bi-mat");
        let thu = |ma: u16, than: &'static str| {
            let m = MayChuGia::chay(Arc::new(move |_, _| (ma, than.to_string())));
            let kq = do_vung(&Url::parse(&m.dia_chi()).unwrap(), "kho", &k);
            let g = m.yeu_cau.lock().unwrap();
            assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str()), ("HEAD", "/kho/"));
            kq
        };
        assert_eq!(thu(301, "@dau x-amz-bucket-region: ap-southeast-1\n"), Ok("ap-southeast-1".into()));
        assert_eq!(thu(403, "@dau x-amz-bucket-region: eu-west-2\n"), Ok("eu-west-2".into()));
        assert_eq!(thu(200, ""), Ok("us-east-1".into()), "không có header mà thành công");
        assert_eq!(thu(404, ""), Err(LoiS3::KhongCoBucket));
        assert_eq!(thu(403, ""), Err(LoiS3::TuChoi));
        assert_eq!(thu(301, "@dau x-amz-bucket-region: ../xau\n"), Err(LoiS3::SaiVung), "header lạ bị bỏ");
    }
}
