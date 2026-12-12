//! Kho đối tượng đã đăng nhập (RustFS / MinIO, Amazon S3, Google Cloud Storage): phần không bí mật (tên, loại, địa chỉ,
//! thư mục dùng lần trước) nằm trong cấu hình dạng JSON; khoá truy cập chỉ ở kho khoá mã hoá của app, theo mã kho.
//! Kèm các việc chạy ở luồng nền của hộp đăng nhập và hộp duyệt: thử đăng nhập, liệt kê bucket, dò vùng Amazon S3,
//! liệt kê một thư mục.

use serde::{Deserialize, Serialize};
use url::Url;

use super::bi_mat::{self, KhoBiMat, NHOM_BOC_TACH, NHOM_SCAN_CANON};
use super::luu_tru::{chuan_hoa_tien_to, url_endpoint, CauHinhLuuTru, DichMay, KhoaTruyCap, LoaiLuuTru, GCS_ENDPOINT};
use super::s3::{self, KhachS3, LoiS3, TrangMuc, ENDPOINT_S3_GOC, NGHI_THU_LAI, SO_LAN_TOI_DA};

/// Địa chỉ máy chủ RustFS điền sẵn ở hộp đăng nhập. Rỗng = chưa có máy chủ, để ô trống.
pub const DIA_CHI_RUSTFS_MAC_DINH: &str = "";
/// Vùng ký của RustFS / MinIO (máy chủ tự dựng không xét vùng).
pub const VUNG_RUSTFS: &str = "us-east-1";
const VUNG_GCS: &str = "auto";

pub use super::luu_tru::ViTriKho;

/// Một kho đã đăng nhập.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KhoDangNhap {
    /// Mã ngắn ổn định, tên mục khoá trong kho bí mật. Kho chuyển từ cấu hình cũ mang mã trùng khoá loại (`minio`…).
    pub ma: String,
    /// Tên hiển thị, sửa được.
    #[serde(default)]
    pub ten: String,
    pub loai: LoaiLuuTru,
    /// Địa chỉ máy chủ (RustFS / MinIO). Amazon S3 và Google Cloud Storage không dùng.
    #[serde(default)]
    pub dia_chi: String,
    /// Khoá không có quyền liệt kê bucket: hộp duyệt cho gõ tên bucket.
    #[serde(default)]
    pub khong_liet_ke_bucket: bool,
    /// Thư mục duyệt lần trước của kho này.
    #[serde(default)]
    pub lan_cuoi: Option<ViTriKho>,
    /// Bốn ký tự cuối của Access key, chỉ để hiện "…7XQ2" phân biệt các kho cùng loại. Không bao giờ dài hơn bốn ký tự,
    /// không bao giờ là Secret key.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub goi_y_khoa: String,
}

/// Thư mục trong kho mà Bóc tách đang lấy văn bản (tự chứa, đủ để mở lại từ "Làm tiếp gần đây").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NguonKho {
    pub ma_kho: String,
    pub bucket: String,
    pub tien_to: String,
    pub vung: String,
}

impl NguonKho {
    pub fn vi_tri(&self) -> ViTriKho {
        ViTriKho { bucket: self.bucket.clone(), tien_to: self.tien_to.clone(), vung: self.vung.clone() }
    }
}

impl KhoDangNhap {
    pub fn ten_loai(&self) -> &'static str {
        ten_loai(self.loai)
    }

    /// Địa chỉ để hiện cho người dùng (không có thông tin đăng nhập).
    pub fn dia_chi_hien(&self) -> String {
        match self.loai {
            LoaiLuuTru::MinIo => self.dia_chi.trim().to_string(),
            LoaiLuuTru::S3 => "s3.amazonaws.com".into(),
            LoaiLuuTru::Gcs => "storage.googleapis.com".into(),
            LoaiLuuTru::OCung => String::new(),
        }
    }

    /// Máy chủ gọn để hiện: RustFS / MinIO là "máy:cổng" (bỏ http://), Amazon S3 / Google Cloud là tên miền dịch vụ.
    pub fn may_chu(&self) -> String {
        match self.loai {
            LoaiLuuTru::MinIo => may_chu_tu_dia_chi(&self.dia_chi).unwrap_or_else(|| self.dia_chi.trim().to_string()),
            _ => self.dia_chi_hien(),
        }
    }

    /// "…7XQ2" (bốn ký tự cuối Access key) nếu đã biết.
    pub fn tai_khoan_hien(&self) -> Option<String> {
        let g = self.goi_y_khoa.trim();
        (!g.is_empty()).then(|| format!("…{g}"))
    }

    /// Dòng phụ ngắn ở menu chọn kho: "máy chủ · …7XQ2". `goi_y` thay cho gợi ý khoá đã lưu khi kho chưa ghi.
    pub fn mo_ta_ngan(&self, goi_y: Option<&str>) -> String {
        let tk = self.tai_khoan_hien().or_else(|| goi_y.filter(|g| !g.is_empty()).map(|g| format!("…{g}")));
        [Some(self.may_chu()), tk].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// Dòng phụ ở danh sách kho của Cấu hình: "máy chủ · tài khoản …7XQ2 · lần trước: bucket/thư-mục" (thiếu phần nào bỏ phần đó).
    pub fn mo_ta_day_du(&self) -> String {
        let lan_truoc = self.lan_cuoi.as_ref().filter(|v| !v.bucket.trim().is_empty()).map(|v| {
            let tt = v.tien_to.trim().trim_end_matches('/');
            if tt.is_empty() { format!("lần trước: {}", v.bucket.trim()) } else { format!("lần trước: {}/{tt}", v.bucket.trim()) }
        });
        [Some(self.may_chu()), self.tai_khoan_hien().map(|t| format!("tài khoản {t}")), lan_truoc].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// Địa chỉ gốc dùng liệt kê bucket.
    fn endpoint_goc(&self) -> Result<Url, LoiS3> {
        let loi = || LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into());
        match self.loai {
            LoaiLuuTru::MinIo => url_endpoint(&self.dia_chi).ok_or_else(loi),
            LoaiLuuTru::S3 => Url::parse(ENDPOINT_S3_GOC).map_err(|_| loi()),
            LoaiLuuTru::Gcs => Url::parse(GCS_ENDPOINT).map_err(|_| loi()),
            LoaiLuuTru::OCung => Err(LoiS3::CauHinh("Ổ cứng không phải kho.".into())),
        }
    }

    /// Vùng dùng để ký yêu cầu cấp tài khoản (liệt kê bucket).
    fn vung_tai_khoan(&self) -> &'static str {
        match self.loai {
            LoaiLuuTru::Gcs => VUNG_GCS,
            _ => VUNG_RUSTFS,
        }
    }

    /// Đích đầy đủ cho một thư mục trong bucket; `vung` rỗng thì dùng vùng mặc định của loại kho.
    pub fn dich(&self, vi_tri: &ViTriKho) -> DichMay {
        let vung = match self.loai {
            LoaiLuuTru::S3 if vi_tri.vung.trim().is_empty() => VUNG_RUSTFS.to_string(),
            LoaiLuuTru::S3 => vi_tri.vung.trim().to_string(),
            LoaiLuuTru::Gcs => VUNG_GCS.to_string(),
            _ => VUNG_RUSTFS.to_string(),
        };
        let endpoint = if self.loai == LoaiLuuTru::MinIo { self.dia_chi.trim().to_string() } else { String::new() };
        DichMay { endpoint, vung, bucket: vi_tri.bucket.trim().to_string(), tien_to: chuan_hoa_tien_to(&vi_tri.tien_to) }
    }

    pub fn dich_nguon(&self, n: &NguonKho) -> DichMay {
        self.dich(&n.vi_tri())
    }

    /// `s3://bucket/thư-mục` (Google Cloud Storage: `gs://…`) của một vị trí trong kho này.
    pub fn duong_dan(&self, vi_tri: &ViTriKho) -> String {
        super::luu_tru::duong_dan_hien(self.loai, &self.dich(vi_tri))
    }
}

pub fn ten_loai(loai: LoaiLuuTru) -> &'static str {
    match loai {
        LoaiLuuTru::MinIo => "RustFS / MinIO nội bộ",
        LoaiLuuTru::S3 => "Amazon S3",
        LoaiLuuTru::Gcs => "Google Cloud Storage",
        LoaiLuuTru::OCung => "Ổ cứng",
    }
}

/// Ba loại kho đám mây theo thứ tự hiện (dải chọn loại ở hộp đăng nhập, nhóm ở danh sách và menu kho).
pub const THU_TU_LOAI: [LoaiLuuTru; 3] = [LoaiLuuTru::MinIo, LoaiLuuTru::S3, LoaiLuuTru::Gcs];

/// Tên ngắn của loại kho (dải chọn loại, tiêu đề nhóm).
pub fn ten_loai_ngan(loai: LoaiLuuTru) -> &'static str {
    match loai {
        LoaiLuuTru::MinIo => "RustFS / MinIO",
        LoaiLuuTru::S3 => "Amazon S3",
        LoaiLuuTru::Gcs => "Google Cloud",
        LoaiLuuTru::OCung => "Ổ cứng",
    }
}

/// Kho chia theo loại, theo thứ tự `THU_TU_LOAI`; trong nhóm giữ thứ tự của `ds`. Bỏ nhóm rỗng.
pub fn nhom_theo_loai(ds: &[KhoDangNhap]) -> Vec<(LoaiLuuTru, Vec<&KhoDangNhap>)> {
    THU_TU_LOAI
        .iter()
        .filter_map(|&l| {
            let nhom: Vec<&KhoDangNhap> = ds.iter().filter(|k| k.loai == l).collect();
            (!nhom.is_empty()).then_some((l, nhom))
        })
        .collect()
}

/// "máy:cổng" của địa chỉ RustFS / MinIO (không hợp lệ: `None`).
fn may_chu_tu_dia_chi(dia_chi: &str) -> Option<String> {
    let u = url_endpoint(dia_chi)?;
    let h = u.host_str()?;
    Some(match u.port() {
        Some(p) => format!("{h}:{p}"),
        None => h.to_string(),
    })
}

/// Bốn ký tự cuối của Access key (để hiện "…7XQ2"); không có khoá thì rỗng.
pub fn goi_y_khoa(access: &str) -> String {
    // Service account: không có Access key để gợi ý
    if access.trim().starts_with(super::luu_tru::TIEN_TO_SA) {
        return String::new();
    }
    let a: Vec<char> = access.trim().chars().collect();
    a[a.len().saturating_sub(4)..].iter().collect()
}

/// Tên hiển thị tự đặt: "<loại> <máy chủ> · …<4 ký tự cuối Access key>", ví dụ "MinIO 10.20.0.56:9000 · …user",
/// "Amazon S3 · …7XQ2", "Google Cloud · …K9PA". Không có Access key thì bỏ phần tài khoản. Lấy ký tự cuối vì đầu khoá
/// cùng loại thường giống nhau (AKIA…, GOOG…).
pub fn ten_tu_dong(loai: LoaiLuuTru, dia_chi: &str, access: &str) -> String {
    let dau = match loai {
        LoaiLuuTru::MinIo => match may_chu_tu_dia_chi(dia_chi) {
            Some(h) => format!("MinIO {h}"),
            None => "MinIO".into(),
        },
        LoaiLuuTru::S3 => "Amazon S3".into(),
        LoaiLuuTru::Gcs => "Google Cloud".into(),
        LoaiLuuTru::OCung => return "Ổ cứng".into(),
    };
    let tk = goi_y_khoa(access);
    if tk.is_empty() { dau } else { format!("{dau} · …{tk}") }
}

/// Tên `ten` đã có ở kho khác trong `ds` (không phân biệt hoa thường, bỏ qua kho mã `bo_qua_ma`).
pub fn trung_ten(ten: &str, ds: &[KhoDangNhap], bo_qua_ma: Option<&str>) -> bool {
    let t = ten.trim().to_lowercase();
    ds.iter().any(|k| Some(k.ma.as_str()) != bo_qua_ma && k.ten.trim().to_lowercase() == t)
}

/// Tên không trùng kho khác: chưa trùng thì giữ nguyên, trùng thì thêm "(2)", "(3)"… (tên đã có hậu tố số thì thay số).
pub fn ten_khong_trung(ten: &str, ds: &[KhoDangNhap], bo_qua_ma: Option<&str>) -> String {
    let ten = ten.trim();
    if ten.is_empty() || !trung_ten(ten, ds, bo_qua_ma) {
        return ten.to_string();
    }
    let goc = bo_hau_to_so(ten);
    (2u32..).map(|n| format!("{goc} ({n})")).find(|t| !trung_ten(t, ds, bo_qua_ma)).unwrap_or_default()
}

/// "Tên (3)" → "Tên".
fn bo_hau_to_so(ten: &str) -> &str {
    let Some((goc, so)) = ten.strip_suffix(')').and_then(|t| t.rsplit_once(" (")) else { return ten };
    if !so.is_empty() && so.chars().all(|c| c.is_ascii_digit()) && !goc.trim().is_empty() { goc.trim_end() } else { ten }
}

/// Câu báo kết nối thành công: "Đã kết nối · 7 bucket: a, b, c, d, e +2", hoặc câu giải thích khi khoá không liệt kê được bucket.
pub fn tom_tat_ket_noi(ds: Option<&[String]>) -> String {
    const TOI_DA: usize = 5;
    match ds {
        None => "Đã kết nối · khoá không có quyền liệt kê bucket (gõ tên bucket khi duyệt)".into(),
        Some([]) => "Đã kết nối · 0 bucket".into(),
        Some(ds) => {
            let ten = ds.iter().take(TOI_DA).map(String::as_str).collect::<Vec<_>>().join(", ");
            let con = if ds.len() > TOI_DA { format!(" +{}", ds.len() - TOI_DA) } else { String::new() };
            format!("Đã kết nối · {} bucket: {ten}{con}", ds.len())
        }
    }
}

/// Mã kho mới: 8 ký tự thập lục phân ngẫu nhiên, chưa có trong `da_co`.
pub fn ma_moi(da_co: &[KhoDangNhap]) -> String {
    loop {
        let mut b = [0u8; 4];
        if getrandom::getrandom(&mut b).is_err() {
            // Hệ điều hành không cấp số ngẫu nhiên: lấy theo đồng hồ, vẫn tránh trùng bằng vòng lặp
            b = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()).to_le_bytes();
        }
        let ma: String = b.iter().map(|x| format!("{x:02x}")).collect();
        if !da_co.iter().any(|k| k.ma == ma) {
            return ma;
        }
    }
}

/// Danh sách kho từ JSON của cấu hình: hỏng hay thiếu thì bỏ phần đó. Bỏ kho loại Ổ cứng, mã rỗng hoặc trùng.
pub fn doc_ds_json(s: &str) -> Vec<KhoDangNhap> {
    let Ok(mang) = serde_json::from_str::<Vec<serde_json::Value>>(s) else { return Vec::new() };
    let mut ra: Vec<KhoDangNhap> = Vec::new();
    for v in mang {
        let Ok(mut k) = serde_json::from_value::<KhoDangNhap>(v) else { continue };
        k.ma = k.ma.trim().to_string();
        k.goi_y_khoa = goi_y_khoa(&k.goi_y_khoa);
        if k.ma.is_empty() || k.loai == LoaiLuuTru::OCung || ra.iter().any(|x| x.ma == k.ma) {
            continue;
        }
        if k.ten.trim().is_empty() {
            k.ten = ten_tu_dong(k.loai, &k.dia_chi, &k.goi_y_khoa);
        }
        ra.push(k);
    }
    ra
}

pub fn ghi_ds_json(ds: &[KhoDangNhap]) -> String {
    serde_json::to_string(ds).unwrap_or_else(|_| "[]".into())
}

/// Kho chuyển từ cấu hình cũ (ba đích RustFS / MinIO, Amazon S3, Google Cloud Storage cố định): mỗi đích đã khai thành
/// một kho mang mã khoá loại, nhờ đó khoá đã lưu theo loại vẫn đọc được. Thư mục đã khai thành "lần dùng cuối".
pub fn tu_cau_hinh_cu(json: &str) -> Vec<KhoDangNhap> {
    let c = CauHinhLuuTru::doc_json(json);
    let mut ra = Vec::new();
    for (loai, d) in [(LoaiLuuTru::MinIo, &c.minio), (LoaiLuuTru::S3, &c.s3), (LoaiLuuTru::Gcs, &c.gcs)] {
        let da_khai = if loai == LoaiLuuTru::MinIo { !d.endpoint.trim().is_empty() } else { !d.bucket.trim().is_empty() };
        if !da_khai {
            continue;
        }
        let lan_cuoi = (!d.bucket.trim().is_empty()).then(|| ViTriKho { bucket: d.bucket.trim().to_string(), tien_to: chuan_hoa_tien_to(&d.tien_to), vung: if loai == LoaiLuuTru::S3 { d.vung.trim().to_string() } else { String::new() } });
        let dia_chi = if loai == LoaiLuuTru::MinIo { d.endpoint.trim().to_string() } else { String::new() };
        ra.push(KhoDangNhap { ma: loai.khoa().to_string(), ten: ten_tu_dong(loai, &dia_chi, ""), loai, dia_chi, khong_liet_ke_bucket: false, lan_cuoi, goi_y_khoa: String::new() });
    }
    ra
}

/// Mã của kho chuyển từ nơi lưu Scan Canon cũ (ba đích cố định): khoá đã lưu theo loại ở nhóm `luu-tru` vẫn đọc được.
pub fn ma_kho_scan_cu(loai: LoaiLuuTru) -> String {
    format!("sc-{}", loai.khoa())
}

/// Nhóm khoá cũ của kho chuyển từ cấu hình cũ (theo loại), nếu có.
fn nhom_khoa_cu(k: &KhoDangNhap) -> Option<&'static str> {
    if k.ma == k.loai.khoa() {
        Some(NHOM_BOC_TACH)
    } else if k.ma == ma_kho_scan_cu(k.loai) {
        Some(NHOM_SCAN_CANON)
    } else {
        None
    }
}

/// Khoá truy cập của kho: mục theo mã kho; kho chuyển từ cấu hình cũ thì đọc mục cũ theo loại.
pub fn doc_khoa(kho: &dyn KhoBiMat, k: &KhoDangNhap) -> Option<KhoaTruyCap> {
    bi_mat::doc_truy_cap_ma(kho, &k.ma).or_else(|| nhom_khoa_cu(k).and_then(|nhom| bi_mat::doc_truy_cap_nhom(kho, nhom, k.loai)))
}

/// Khoá truy cập của một kho đang ở trạng thái nào (hiện ở danh sách kho).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrangThaiKhoa {
    /// Đã nhớ trong kho khoá mã hoá của app: mở lại app vẫn dùng được.
    DaLuu,
    /// Chỉ giữ trong phiên này (đăng nhập không tick "Nhớ khoá"): đóng app là mất.
    ChiPhien,
    /// Chưa có khoá: phải kết nối (nhập khoá) mới dùng được.
    Chua,
}

impl TrangThaiKhoa {
    /// Có khoá dùng được ngay.
    pub fn co(self) -> bool {
        self != Self::Chua
    }

    pub fn nhan(self) -> &'static str {
        match self {
            Self::DaLuu => "Đã lưu khoá",
            Self::ChiPhien => "Đã kết nối (phiên này)",
            Self::Chua => "Chưa lưu khoá",
        }
    }
}

/// Trạng thái khoá của kho `k` (đọc kho khoá một lần).
pub fn trang_thai_khoa(kho: &dyn KhoBiMat, k: &KhoDangNhap) -> TrangThaiKhoa {
    trang_thai_va_goi_y(kho, k).0
}

/// Trạng thái khoá kèm bốn ký tự cuối Access key của khoá đang có (đọc kho khoá một lần). Không có khoá: `None`.
pub fn trang_thai_va_goi_y(kho: &dyn KhoBiMat, k: &KhoDangNhap) -> (TrangThaiKhoa, Option<String>) {
    let Some(khoa) = doc_khoa(kho, k) else { return (TrangThaiKhoa::Chua, None) };
    let tt = if bi_mat::khoa_ma_chi_trong_phien(kho, &k.ma) { TrangThaiKhoa::ChiPhien } else { TrangThaiKhoa::DaLuu };
    (tt, Some(goi_y_khoa(&khoa.access)).filter(|g| !g.is_empty()))
}

/// Xoá khoá của kho khỏi kho bí mật (cả mục cũ của kho chuyển từ cấu hình cũ), cả bản đã nhớ lẫn bản trong phiên. Kho vẫn
/// còn trong cấu hình.
pub fn xoa_khoa(kho: &dyn KhoBiMat, k: &KhoDangNhap) -> Result<(), String> {
    bi_mat::luu_truy_cap_ma(kho, &k.ma, "", "")?;
    if let Some(nhom) = nhom_khoa_cu(k) {
        bi_mat::luu_truy_cap_nhom(kho, nhom, k.loai, "", "")?;
    }
    Ok(())
}

/// Chuyển ba đích khai trực tiếp của nơi lưu Scan Canon cũ thành kho đã đăng nhập (mã `sc-<loại>`, chưa có thì thêm vào
/// `ds`) và đưa nơi lưu về dạng "kho + bucket + thư mục"; ba đích cũ được để trống nên chỉ chuyển một lần, kể cả khi
/// người dùng đăng xuất kho đó sau này. Trả `true` khi có thay đổi (cần ghi lại cấu hình).
pub fn chuyen_luu_tru_scan_cu(c: &mut CauHinhLuuTru, ds: &mut Vec<KhoDangNhap>) -> bool {
    let mut doi = false;
    for (loai, d) in [(LoaiLuuTru::MinIo, c.minio.clone()), (LoaiLuuTru::S3, c.s3.clone()), (LoaiLuuTru::Gcs, c.gcs.clone())] {
        let da_khai = if loai == LoaiLuuTru::MinIo { !d.endpoint.trim().is_empty() } else { !d.bucket.trim().is_empty() };
        if !da_khai {
            continue;
        }
        let ma = ma_kho_scan_cu(loai);
        let vi_tri = ViTriKho { bucket: d.bucket.trim().to_string(), tien_to: chuan_hoa_tien_to(&d.tien_to), vung: if loai == LoaiLuuTru::S3 { d.vung.trim().to_string() } else { String::new() } };
        let dia_chi = if loai == LoaiLuuTru::MinIo { d.endpoint.trim().to_string() } else { String::new() };
        if !ds.iter().any(|k| k.ma == ma) {
            ds.push(KhoDangNhap { ma: ma.clone(), ten: ten_tu_dong(loai, &dia_chi, ""), loai, dia_chi, khong_liet_ke_bucket: false, lan_cuoi: (!vi_tri.bucket.is_empty()).then(|| vi_tri.clone()), goi_y_khoa: String::new() });
        }
        if c.loai == loai && c.kho_ma.is_empty() {
            c.kho_ma = ma;
            c.vi_tri = vi_tri;
        }
        doi = true;
    }
    if doi {
        // Đã chuyển hết: ba đích cũ để trống (không chuyển lại lần sau)
        let md = CauHinhLuuTru::default();
        (c.minio, c.s3, c.gcs) = (md.minio, md.s3, md.gcs);
    }
    // Đang chọn đám mây mà không có kho nào để trỏ tới (chưa từng khai): về ổ cứng
    if c.loai != LoaiLuuTru::OCung && c.kho_ma.is_empty() {
        c.loai = LoaiLuuTru::OCung;
        doi = true;
    }
    doi
}

/// Thử đăng nhập: `ListBuckets` bằng khoá đã nhập. `Ok(Some(ds))` = đăng nhập tốt và liệt kê được; `Ok(None)` = khoá
/// đúng nhưng không được liệt kê bucket (AccessDenied; Google Cloud Storage còn đòi mã dự án nên báo 400) — vẫn cho lưu,
/// người dùng gõ tên bucket. Lỗi khác (sai khoá, lệch giờ, không nối được…) trả `Err`.
pub fn thu_dang_nhap(loai: LoaiLuuTru, dia_chi: &str, k: &KhoaTruyCap) -> Result<Option<Vec<String>>, LoiS3> {
    let kho = KhoDangNhap { ma: String::new(), ten: String::new(), loai, dia_chi: dia_chi.trim().to_string(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() };
    thu_dang_nhap_tai(&kho, &kho.endpoint_goc()?, k)
}

fn thu_dang_nhap_tai(kho: &KhoDangNhap, endpoint: &Url, k: &KhoaTruyCap) -> Result<Option<Vec<String>>, LoiS3> {
    match s3::liet_ke_bucket(endpoint, kho.vung_tai_khoan(), k) {
        Ok(ds) => Ok(Some(ds)),
        Err(LoiS3::TuChoi) => Ok(None),
        Err(LoiS3::Khac(400, _)) if kho.loai == LoaiLuuTru::Gcs => Ok(None),
        Err(e) => Err(e),
    }
}

/// Kiểm tra kết nối của kho đã đăng nhập: như `thu_dang_nhap` nhưng dùng kho có sẵn. `Ok(Some(ds))` = nối được và liệt
/// kê được bucket; `Ok(None)` = nối được nhưng khoá không có quyền liệt kê bucket.
pub fn kiem_tra_ket_noi(kho: &KhoDangNhap, k: &KhoaTruyCap) -> Result<Option<Vec<String>>, LoiS3> {
    thu_dang_nhap_tai(kho, &kho.endpoint_goc()?, k)
}

/// Liệt kê bucket của kho (hộp duyệt).
pub fn liet_ke_bucket(kho: &KhoDangNhap, k: &KhoaTruyCap) -> Result<Vec<String>, LoiS3> {
    thu_dang_nhap_tai(kho, &kho.endpoint_goc()?, k)?.ok_or(LoiS3::TuChoi)
}

/// Vùng để nói chuyện với `bucket`: Amazon S3 dò theo bucket (dùng `da_biet` nếu có), loại khác có vùng cố định.
fn vung_cho_bucket(kho: &KhoDangNhap, bucket: &str, da_biet: Option<&str>, k: &KhoaTruyCap, endpoint_s3: &Url) -> Result<String, LoiS3> {
    match kho.loai {
        LoaiLuuTru::S3 => match da_biet.filter(|v| !v.trim().is_empty()) {
            Some(v) => Ok(v.trim().to_string()),
            None => s3::do_vung(endpoint_s3, bucket, k),
        },
        LoaiLuuTru::Gcs => Ok(VUNG_GCS.into()),
        _ => Ok(VUNG_RUSTFS.into()),
    }
}

/// Một trang nội dung thư mục `tien_to` của `bucket`: (vùng dùng được, trang). Vùng Amazon S3 đã biết mà bị báo sai thì dò lại một lần.
pub fn liet_ke_muc(kho: &KhoDangNhap, k: &KhoaTruyCap, bucket: &str, vung_biet: Option<&str>, tien_to: &str, token: Option<&str>) -> Result<(String, TrangMuc), LoiS3> {
    let endpoint_s3 = Url::parse(ENDPOINT_S3_GOC).map_err(|_| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?;
    let thu = |vung: &str| -> Result<TrangMuc, LoiS3> {
        let vi_tri = ViTriKho { bucket: bucket.to_string(), tien_to: String::new(), vung: vung.to_string() };
        KhachS3::tu_cau_hinh(kho.loai, &kho.dich(&vi_tri), k, true)?.liet_ke_muc(tien_to, token, SO_LAN_TOI_DA, NGHI_THU_LAI)
    };
    let vung = vung_cho_bucket(kho, bucket, vung_biet, k, &endpoint_s3)?;
    match thu(&vung) {
        Err(LoiS3::SaiVung) if kho.loai == LoaiLuuTru::S3 && vung_biet.is_some() => {
            let vung = s3::do_vung(&endpoint_s3, bucket, k)?;
            thu(&vung).map(|t| (vung, t))
        }
        kq => kq.map(|t| (vung, t)),
    }
}

/// Máy khách ghi vào `vi_tri` của kho; Amazon S3 dò vùng của bucket (dùng vùng đã biết nếu có). Trả (vùng dùng được, kết quả).
fn chay_tren_vi_tri<T>(kho: &KhoDangNhap, k: &KhoaTruyCap, vi_tri: &ViTriKho, viec: impl Fn(&KhachS3) -> Result<T, LoiS3>) -> Result<(String, T), LoiS3> {
    let endpoint_s3 = Url::parse(ENDPOINT_S3_GOC).map_err(|_| LoiS3::CauHinh("Địa chỉ máy chủ không hợp lệ.".into()))?;
    let lam = |vung: &str| -> Result<T, LoiS3> {
        let vt = ViTriKho { vung: vung.to_string(), ..vi_tri.clone() };
        viec(&KhachS3::tu_cau_hinh(kho.loai, &kho.dich(&vt), k, true)?)
    };
    let vung = vung_cho_bucket(kho, &vi_tri.bucket, Some(vi_tri.vung.as_str()), k, &endpoint_s3)?;
    match lam(&vung) {
        Err(LoiS3::SaiVung) if kho.loai == LoaiLuuTru::S3 && !vi_tri.vung.trim().is_empty() => {
            let vung = s3::do_vung(&endpoint_s3, &vi_tri.bucket, k)?;
            lam(&vung).map(|t| (vung, t))
        }
        kq => kq.map(|t| (vung, t)),
    }
}

/// Tạo thư mục con `ten` (một cấp) trong `vi_tri` bằng đối tượng đánh dấu rỗng. Trả (vùng dùng được, khoá đối tượng).
pub fn tao_thu_muc(kho: &KhoDangNhap, k: &KhoaTruyCap, vi_tri: &ViTriKho, ten: &str) -> Result<(String, String), LoiS3> {
    chay_tren_vi_tri(kho, k, vi_tri, |kh| kh.tao_thu_muc(ten))
}

/// Kiểm quyền ghi vào `vi_tri`: ghi rồi xoá một đối tượng nhỏ. Trả vùng dùng được.
pub fn kiem_quyen_ghi(kho: &KhoDangNhap, k: &KhoaTruyCap, vi_tri: &ViTriKho) -> Result<String, LoiS3> {
    chay_tren_vi_tri(kho, k, vi_tri, KhachS3::kiem_quyen_ghi).map(|(v, ())| v)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use zeroize::Zeroizing;

    use super::*;
    use crate::chung::luu_tru_s3::bi_mat::{luu_truy_cap_nhom, KhoBoNho};
    use crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia;

    fn khoa(a: &str, b: &str) -> KhoaTruyCap {
        KhoaTruyCap { access: a.into(), bi_mat: Zeroizing::new(b.into()) }
    }

    fn kho_minio(dia_chi: &str) -> KhoDangNhap {
        KhoDangNhap { ma: "k1".into(), ten: "RustFS thu".into(), loai: LoaiLuuTru::MinIo, dia_chi: dia_chi.into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }
   }

    fn xml_bucket(ten: &[&str]) -> String {
        let ds: String = ten.iter().map(|t| format!("<Bucket><Name>{t}</Name></Bucket>")).collect();
        format!("<ListAllMyBucketsResult><Buckets>{ds}</Buckets></ListAllMyBucketsResult>")
    }

    #[test]
    fn ten_tu_dong_theo_loai_dung_may_chu_va_bon_ky_tu_cuoi_khoa() {
        assert_eq!(ten_tu_dong(LoaiLuuTru::MinIo, "http://10.20.0.56:9000", "minio-user"), "MinIO 10.20.0.56:9000 · …user");
        assert_eq!(ten_tu_dong(LoaiLuuTru::MinIo, "http://10.20.0.36:9000", ""), "MinIO 10.20.0.36:9000");
        assert_eq!(ten_tu_dong(LoaiLuuTru::MinIo, "https://kho.vn", ""), "MinIO kho.vn", "cổng mặc định không hiện");
        assert_eq!(ten_tu_dong(LoaiLuuTru::MinIo, "khong hop le", ""), "MinIO");
        assert_eq!(ten_tu_dong(LoaiLuuTru::S3, "", " AKIAIOSFODNN77XQ2 "), "Amazon S3 · …7XQ2");
        assert_eq!(ten_tu_dong(LoaiLuuTru::Gcs, "", "GOOG1EXYZK9PA"), "Google Cloud · …K9PA");
        assert_eq!(ten_tu_dong(LoaiLuuTru::S3, "", ""), "Amazon S3");
        // Hai khoá Amazon cùng đầu AKIA vẫn ra hai tên khác nhau
        assert_ne!(ten_tu_dong(LoaiLuuTru::S3, "", "AKIAAAAA1111"), ten_tu_dong(LoaiLuuTru::S3, "", "AKIAAAAA2222"));
    }

    #[test]
    fn goi_y_khoa_chi_giu_bon_ky_tu_cuoi() {
        assert_eq!(goi_y_khoa(" AKIAIOSFODNN77XQ2 "), "7XQ2");
        assert_eq!(goi_y_khoa("ab"), "ab");
        assert_eq!(goi_y_khoa(""), "");
        assert_eq!(goi_y_khoa("khoá-đây"), "-đây", "đếm theo ký tự, không cắt giữa chữ có dấu");
        // Đọc từ cấu hình: gợi ý dài bất thường bị cắt về bốn ký tự
        let ds = doc_ds_json(r#"[{"ma":"k1","loai":"S3","goi_y_khoa":"AKIAIOSFODNN77XQ2"}]"#);
        assert_eq!((ds[0].goi_y_khoa.as_str(), ds[0].ten.as_str()), ("7XQ2", "Amazon S3 · …7XQ2"));
    }

    #[test]
    fn mo_ta_kho_gom_may_chu_tai_khoan_va_lan_truoc() {
        let mut k = kho_minio("http://10.20.0.56:9000");
        assert_eq!((k.may_chu().as_str(), k.mo_ta_ngan(None).as_str(), k.mo_ta_day_du().as_str()), ("10.20.0.56:9000", "10.20.0.56:9000", "10.20.0.56:9000"));
        assert_eq!(k.mo_ta_ngan(Some("abcd")), "10.20.0.56:9000 · …abcd", "chưa ghi gợi ý thì dùng gợi ý từ khoá đang có");
        k.goi_y_khoa = "user".into();
        k.lan_cuoi = Some(ViTriKho { bucket: "kho".into(), tien_to: "boc/2026/".into(), vung: String::new() });
        assert_eq!(k.mo_ta_ngan(Some("khac")), "10.20.0.56:9000 · …user");
        assert_eq!(k.mo_ta_day_du(), "10.20.0.56:9000 · tài khoản …user · lần trước: kho/boc/2026");
        let s3 = KhoDangNhap { loai: LoaiLuuTru::S3, dia_chi: String::new(), lan_cuoi: Some(ViTriKho { bucket: "b".into(), tien_to: String::new(), vung: String::new() }), ..k };
        assert_eq!(s3.mo_ta_day_du(), "s3.amazonaws.com · tài khoản …user · lần trước: b");
    }

    #[test]
    fn ten_khong_trung_them_so_va_bo_qua_kho_dang_sua() {
        let ds = [KhoDangNhap { ma: "a".into(), ten: "Kho Hà Nội".into(), ..kho_minio("") }, KhoDangNhap { ma: "b".into(), ten: "kho hà nội (2)".into(), ..kho_minio("") }, KhoDangNhap { ma: "c".into(), ten: "Amazon S3".into(), ..kho_minio("") }];
        assert_eq!(ten_khong_trung("Kho mới", &ds, None), "Kho mới");
        assert_eq!(ten_khong_trung("  KHO HÀ NỘI ", &ds, None), "KHO HÀ NỘI (3)", "không phân biệt hoa thường, bỏ qua số đã dùng");
        assert_eq!(ten_khong_trung("Kho Hà Nội (2)", &ds, None), "Kho Hà Nội (3)", "đã có hậu tố số thì thay số");
        assert_eq!(ten_khong_trung("Amazon S3", &ds, None), "Amazon S3 (2)");
        assert_eq!(ten_khong_trung("Kho Hà Nội", &ds, Some("a")), "Kho Hà Nội", "kho đang sửa không tính là trùng với chính nó");
        assert_eq!(ten_khong_trung("", &ds, None), "");
        assert!(trung_ten("amazon s3", &ds, None) && !trung_ten("amazon s3", &ds, Some("c")));
        assert_eq!(ten_khong_trung("(2)", &[KhoDangNhap { ten: "(2)".into(), ..kho_minio("") }], None), "(2) (2)");
    }

    #[test]
    fn nhom_theo_loai_theo_thu_tu_co_dinh_bo_nhom_rong() {
        let k = |ma: &str, loai| KhoDangNhap { ma: ma.into(), loai, ..kho_minio("") };
        let ds = [k("g1", LoaiLuuTru::Gcs), k("m1", LoaiLuuTru::MinIo), k("g2", LoaiLuuTru::Gcs), k("m2", LoaiLuuTru::MinIo)];
        let nhom: Vec<(LoaiLuuTru, Vec<&str>)> = nhom_theo_loai(&ds).into_iter().map(|(l, v)| (l, v.iter().map(|k| k.ma.as_str()).collect())).collect();
        assert_eq!(nhom, [(LoaiLuuTru::MinIo, vec!["m1", "m2"]), (LoaiLuuTru::Gcs, vec!["g1", "g2"])], "Amazon S3 rỗng thì bỏ; trong nhóm giữ thứ tự");
        assert!(nhom_theo_loai(&[]).is_empty());
        assert_eq!(THU_TU_LOAI.map(ten_loai_ngan), ["RustFS / MinIO", "Amazon S3", "Google Cloud"]);
    }

    #[test]
    fn trang_thai_va_goi_y_lay_tu_khoa_dang_co() {
        let bm = KhoBoNho::default();
        let k = kho_minio("http://a:9000");
        assert_eq!(trang_thai_va_goi_y(&bm, &k), (TrangThaiKhoa::Chua, None));
        bi_mat::luu_truy_cap_ma(&bm, "k1", "AKIAEXAMPLE7XQ2", "BI-MAT-KHONG-LO").unwrap();
        assert_eq!(trang_thai_va_goi_y(&bm, &k), (TrangThaiKhoa::DaLuu, Some("7XQ2".to_string())));
    }

    #[test]
    fn dia_chi_rustfs_mac_dinh_de_trong_cho_den_khi_co_may_chu() {
        assert_eq!(DIA_CHI_RUSTFS_MAC_DINH, "");
    }

    #[test]
    fn json_di_het_vong_bo_phan_hong_va_khong_chua_khoa() {
        let mut a = kho_minio("http://10.20.0.36:9000");
        a.lan_cuoi = Some(ViTriKho { bucket: "b".into(), tien_to: "x/y/".into(), vung: String::new() });
        let b = KhoDangNhap { ma: "k2".into(), ten: "Amazon S3 · …7XQ2".into(), loai: LoaiLuuTru::S3, dia_chi: String::new(), khong_liet_ke_bucket: true, lan_cuoi: None, goi_y_khoa: "7XQ2".into() };
        let j = ghi_ds_json(&[a.clone(), b.clone()]);
        assert!(!j.to_lowercase().contains("secret") && !j.contains("bi_mat") && !j.contains('\n'));
        assert_eq!(doc_ds_json(&j), [a.clone(), b]);
        for s in ["", "abc", "{}", "[1,2]", "[{\"ma\":\"\",\"loai\":\"S3\"}]", "[{\"ma\":\"x\",\"loai\":\"OCung\"}]", "[{\"ma\":\"x\",\"loai\":\"Khac\"}]"] {
            assert!(doc_ds_json(s).is_empty(), "{s:?}");
        }
        let trung = format!("[{{\"ma\":\"k1\",\"loai\":\"S3\"}},{{\"ma\":\"k1\",\"loai\":\"Gcs\"}}]");
        let ds = doc_ds_json(&trung);
        assert_eq!(ds.len(), 1, "mã trùng chỉ giữ kho đầu");
        assert_eq!(ds[0].ten, "Amazon S3", "thiếu tên thì tự đặt");
    }

    #[test]
    fn chuyen_cau_hinh_cu_giu_thu_muc_va_doc_duoc_khoa_cu() {
        let cu = r#"{"loai":"S3","thu_muc":"/x","minio":{"endpoint":"http://10.20.0.36:9000","vung":"us-east-1","bucket":"b1","tien_to":"/boc//2026"},"s3":{"vung":"ap-southeast-1","bucket":"kho-s3","tien_to":""},"gcs":{"bucket":""}}"#;
        let ds = tu_cau_hinh_cu(cu);
        assert_eq!(ds.iter().map(|k| (k.ma.as_str(), k.loai)).collect::<Vec<_>>(), [("minio", LoaiLuuTru::MinIo), ("s3", LoaiLuuTru::S3)], "đích chưa khai bị bỏ");
        assert_eq!(ds[0].ten, "MinIO 10.20.0.36:9000");
        assert_eq!(ds[0].lan_cuoi, Some(ViTriKho { bucket: "b1".into(), tien_to: "boc/2026/".into(), vung: String::new() }));
        assert_eq!(ds[1].lan_cuoi.as_ref().map(|v| v.vung.as_str()), Some("ap-southeast-1"));
        let kho = KhoBoNho::default();
        luu_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo, "cu-user", "cu-pass").unwrap();
        assert_eq!(doc_khoa(&kho, &ds[0]).unwrap().access, "cu-user", "khoá cũ theo loại vẫn đọc được");
        assert!(doc_khoa(&kho, &ds[1]).is_none());
        xoa_khoa(&kho, &ds[0]).unwrap();
        assert_eq!(kho.so_muc(), 0, "xoá cả mục cũ");
        for s in ["", "abc", "{}"] {
            assert!(tu_cau_hinh_cu(s).is_empty());
        }
    }

    #[test]
    fn khoa_theo_ma_khong_lan_giua_cac_kho() {
        let kho = KhoBoNho::default();
        let (a, b) = (kho_minio("http://a:9000"), KhoDangNhap { ma: "k2".into(), ..kho_minio("http://b:9000") });
        bi_mat::luu_truy_cap_ma(&kho, &a.ma, "ua", "pa").unwrap();
        bi_mat::luu_truy_cap_ma(&kho, &b.ma, "ub", "pb").unwrap();
        assert_eq!(doc_khoa(&kho, &a).unwrap().access, "ua");
        xoa_khoa(&kho, &a).unwrap();
        assert!(doc_khoa(&kho, &a).is_none());
        assert_eq!(doc_khoa(&kho, &b).unwrap().access, "ub");
    }

    #[test]
    fn tom_tat_ket_noi_cat_nam_ten_dau_va_bao_so_con_lai() {
        let ds = |n: usize| (1..=n).map(|i| format!("b{i}")).collect::<Vec<_>>();
        assert_eq!(tom_tat_ket_noi(Some(&ds(0))), "Đã kết nối · 0 bucket");
        assert_eq!(tom_tat_ket_noi(Some(&ds(3))), "Đã kết nối · 3 bucket: b1, b2, b3");
        assert_eq!(tom_tat_ket_noi(Some(&ds(5))), "Đã kết nối · 5 bucket: b1, b2, b3, b4, b5");
        assert_eq!(tom_tat_ket_noi(Some(&ds(8))), "Đã kết nối · 8 bucket: b1, b2, b3, b4, b5 +3");
        assert!(tom_tat_ket_noi(None).contains("không có quyền liệt kê bucket"));
    }

    #[test]
    fn kiem_tra_ket_noi_phan_biet_liet_ke_duoc_khong_duoc_va_loi() {
        let k = khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO");
        let m = MayChuGia::chay(Arc::new(|_, _| (200, xml_bucket(&["b1"]))));
        assert_eq!(kiem_tra_ket_noi(&kho_minio(&m.dia_chi()), &k), Ok(Some(vec!["b1".to_string()])));
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>AccessDenied</Code></Error>".into())));
        assert_eq!(kiem_tra_ket_noi(&kho_minio(&m.dia_chi()), &k), Ok(None));
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>InvalidAccessKeyId</Code></Error>".into())));
        assert_eq!(kiem_tra_ket_noi(&kho_minio(&m.dia_chi()), &k), Err(LoiS3::SaiKhoa));
    }

    /// Chẩn đoán với máy chủ thật, chạy tay: `SOHOA_S3_DIA_CHI=http://máy:9000 SOHOA_S3_ACCESS=… SOHOA_S3_SECRET=…
    /// [SOHOA_S3_BUCKET=…] cargo test --release duyet_kho_that -- --ignored --nocapture`. Thiếu biến thì bỏ qua. Chỉ in
    /// danh sách bucket và cấp đầu của một bucket; không in khoá.
    #[test]
    #[ignore = "cần máy chủ RustFS / MinIO thật và biến môi trường SOHOA_S3_*"]
    fn duyet_kho_that() {
        let bien = |t: &str| std::env::var(t).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let (Some(dia_chi), Some(access), Some(bi_mat)) = (bien("SOHOA_S3_DIA_CHI"), bien("SOHOA_S3_ACCESS"), bien("SOHOA_S3_SECRET")) else {
            eprintln!("Thiếu SOHOA_S3_DIA_CHI / SOHOA_S3_ACCESS / SOHOA_S3_SECRET: bỏ qua.");
            return;
        };
        let k = KhoaTruyCap { access, bi_mat: Zeroizing::new(bi_mat) };
        let kho = KhoDangNhap { ma: "chan-doan".into(), ten: "chẩn đoán".into(), loai: LoaiLuuTru::MinIo, dia_chi, khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() };
        let ds = match kiem_tra_ket_noi(&kho, &k) {
            Ok(ds) => ds,
            Err(e) => {
                eprintln!("Kiểm tra kết nối lỗi: {}", e.chu());
                return;
            }
        };
        eprintln!("{}", tom_tat_ket_noi(ds.as_deref()));
        eprintln!("Bucket: {:?}", ds.as_deref().unwrap_or_default());
        let Some(bucket) = bien("SOHOA_S3_BUCKET").or_else(|| ds.and_then(|d| d.into_iter().next())) else {
            eprintln!("Không biết bucket nào để duyệt: đặt SOHOA_S3_BUCKET.");
            return;
        };
        match liet_ke_muc(&kho, &k, &bucket, None, "", None) {
            Ok((_, t)) => {
                let pdf = t.doi_tuong.iter().filter(|d| d.khoa.to_lowercase().ends_with(".pdf")).count();
                eprintln!("Bucket {bucket}: {} thư mục {:?} · {pdf} PDF · {} file khác{}", t.thu_muc.len(), t.thu_muc, t.doi_tuong.len() - pdf, if t.trang_ke.is_some() { " (còn trang kế)" } else { "" });
            }
            Err(e) => eprintln!("Liệt kê bucket {bucket} lỗi: {}", e.chu()),
        }
    }

    fn luu_tru_cu_json() -> &'static str {
        r#"{"loai":"MinIo","thu_muc":"/quet","minio":{"endpoint":"http://10.20.0.36:9000","vung":"us-east-1","bucket":"b1","tien_to":"/boc//2026"},"s3":{"vung":"ap-southeast-1","bucket":"kho-s3","tien_to":"x"},"gcs":{"bucket":""}}"#
    }

    #[test]
    fn chuyen_noi_luu_scan_cu_thanh_kho_chung_mot_lan_va_doc_duoc_khoa_cu() {
        let mut c = CauHinhLuuTru::doc_json(luu_tru_cu_json());
        let mut ds = vec![KhoDangNhap { ma: "minio".into(), ten: "kho Bóc tách".into(), ..kho_minio("http://khac:9000") }];
        assert!(chuyen_luu_tru_scan_cu(&mut c, &mut ds));
        // Mã riêng (sc-…) nên không đụng kho cùng loại do Bóc tách chuyển (mã "minio")
        assert_eq!(ds.iter().map(|k| k.ma.as_str()).collect::<Vec<_>>(), ["minio", "sc-minio", "sc-s3"], "đích chưa khai (gcs) bị bỏ");
        assert_eq!(ds[1].dia_chi, "http://10.20.0.36:9000");
        assert_eq!((c.loai, c.kho_ma.as_str(), c.vi_tri.bucket.as_str(), c.vi_tri.tien_to.as_str()), (LoaiLuuTru::MinIo, "sc-minio", "b1", "boc/2026/"));
        assert_eq!(c.thu_muc, "/quet", "thư mục ở máy giữ nguyên");
        assert_eq!(ds[2].lan_cuoi.as_ref().map(|v| (v.bucket.as_str(), v.vung.as_str())), Some(("kho-s3", "ap-southeast-1")));
        // Ba đích cũ đã để trống: chuyển lần hai không thêm gì (kể cả khi người dùng đã đăng xuất kho)
        let mut ds2 = ds.clone();
        ds2.retain(|k| k.ma != "sc-minio");
        assert!(!chuyen_luu_tru_scan_cu(&mut c, &mut ds2));
        assert_eq!(ds2.len(), 2);
        // JSON ghi lại đọc lại được và không còn đích cũ
        let lai = CauHinhLuuTru::doc_json(&c.ghi_json());
        assert_eq!((lai.kho_ma.as_str(), lai.minio.endpoint.as_str()), ("sc-minio", ""));
        // Khoá đã lưu ở nhóm cũ "luu-tru" đọc được, khoá của kho Bóc tách cùng loại không lẫn vào
        let kho = KhoBoNho::default();
        luu_truy_cap_nhom(&kho, NHOM_SCAN_CANON, LoaiLuuTru::MinIo, "scan-user", "scan-pass").unwrap();
        luu_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo, "bt-user", "bt-pass").unwrap();
        assert_eq!(doc_khoa(&kho, &ds[1]).unwrap().access, "scan-user");
        assert_eq!(doc_khoa(&kho, &ds[0]).unwrap().access, "bt-user");
        xoa_khoa(&kho, &ds[1]).unwrap();
        assert!(doc_khoa(&kho, &ds[1]).is_none());
        assert_eq!(doc_khoa(&kho, &ds[0]).unwrap().access, "bt-user", "đăng xuất kho này không đụng khoá của kho kia");
    }

    #[test]
    fn chuyen_noi_luu_scan_cu_khong_lam_hong_cau_hinh_cu() {
        let mut ds = Vec::new();
        for (json, loai) in [("", LoaiLuuTru::OCung), ("hỏng", LoaiLuuTru::OCung), (r#"{"loai":"OCung","thu_muc":"/a"}"#, LoaiLuuTru::OCung)] {
            let mut c = CauHinhLuuTru::doc_json(json);
            assert!(!chuyen_luu_tru_scan_cu(&mut c, &mut ds), "{json:?}");
            assert_eq!(c.loai, loai);
        }
        assert!(ds.is_empty());
        // Chọn đám mây nhưng chưa từng khai: về ổ cứng, không tạo kho rỗng
        let mut c = CauHinhLuuTru::doc_json(r#"{"loai":"S3","thu_muc":"/a","s3":{"bucket":""}}"#);
        assert!(chuyen_luu_tru_scan_cu(&mut c, &mut ds));
        assert_eq!((c.loai, c.thu_muc.as_str()), (LoaiLuuTru::OCung, "/a"));
        assert!(ds.is_empty());
        // Đích khác loại đang chọn vẫn được chuyển, nơi lưu giữ nguyên Ổ cứng
        let mut c = CauHinhLuuTru::doc_json(r#"{"loai":"OCung","s3":{"bucket":"b","vung":"eu-west-1"}}"#);
        assert!(chuyen_luu_tru_scan_cu(&mut c, &mut ds));
        assert_eq!((c.loai, c.kho_ma.as_str(), ds.len()), (LoaiLuuTru::OCung, "", 1));
    }

    fn may_chu_ghi(trang_thai: u16, ma: &'static str) -> MayChuGia {
        MayChuGia::chay(Arc::new(move |y, _| if y.phuong_thuc == "GET" { (200, String::new()) } else if y.phuong_thuc == "PUT" { (trang_thai, if trang_thai == 200 { String::new() } else { format!("<Error><Code>{ma}</Code></Error>") }) } else { (204, String::new()) }))
    }

    #[test]
    fn tao_thu_muc_moi_ghi_doi_tuong_danh_dau_rong_duoi_tien_to_va_khong_lo_khoa() {
        let m = may_chu_ghi(200, "");
        let k = khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO");
        let vt = ViTriKho { bucket: "kho".into(), tien_to: "quet/2026/".into(), vung: String::new() };
        let (vung, khoa_dt) = tao_thu_muc(&kho_minio(&m.dia_chi()), &k, &vt, "  HS-01 ").unwrap();
        assert_eq!((vung.as_str(), khoa_dt.as_str()), ("us-east-1", "quet/2026/HS-01/"));
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].phuong_thuc.as_str(), g[0].duong_dan.as_str(), g[0].than.len()), ("PUT", "/kho/quet/2026/HS-01/", 0), "đối tượng đánh dấu rỗng, khoá kết thúc bằng /");
        assert!(!format!("{:?}", g[0].truy_van).contains("SECRET-KHONG-DUOC-LO"));
        drop(g);
        // Tên sai thì không gửi gì
        for sai in ["", "a/b", "..", "x\\y"] {
            assert!(matches!(tao_thu_muc(&kho_minio(&m.dia_chi()), &k, &vt, sai), Err(LoiS3::CauHinh(_))), "{sai:?}");
        }
        assert_eq!(m.so_yeu_cau(), 1);
        // Không có quyền ghi: báo lỗi rõ
        let tu_choi = may_chu_ghi(403, "AccessDenied");
        assert_eq!(tao_thu_muc(&kho_minio(&tu_choi.dia_chi()), &k, &vt, "moi"), Err(LoiS3::TuChoi));
    }

    #[test]
    fn kiem_quyen_ghi_ghi_roi_xoa_doi_tuong_nho_loi_thi_bao() {
        let k = khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO");
        let vt = ViTriKho { bucket: "kho".into(), tien_to: "quet/".into(), vung: String::new() };
        let m = may_chu_ghi(200, "");
        assert_eq!(kiem_quyen_ghi(&kho_minio(&m.dia_chi()), &k, &vt), Ok("us-east-1".to_string()));
        {
            let g = m.yeu_cau.lock().unwrap();
            let kieu: Vec<(&str, &str)> = g.iter().map(|y| (y.phuong_thuc.as_str(), y.duong_dan.as_str())).collect();
            assert_eq!(kieu, [("PUT", "/kho/quet/.sohoa-sm-kiem-tra-ghi"), ("DELETE", "/kho/quet/.sohoa-sm-kiem-tra-ghi")]);
        }
        // Không xoá được (khoá chỉ có quyền ghi) vẫn tính là ghi được
        let khong_xoa = MayChuGia::chay(Arc::new(|y, _| if y.phuong_thuc == "DELETE" { (403, "<Error><Code>AccessDenied</Code></Error>".into()) } else { (200, String::new()) }));
        assert!(kiem_quyen_ghi(&kho_minio(&khong_xoa.dia_chi()), &k, &vt).is_ok());
        // 403 khi ghi, sai khoá, thiếu bucket
        assert_eq!(kiem_quyen_ghi(&kho_minio(&may_chu_ghi(403, "AccessDenied").dia_chi()), &k, &vt), Err(LoiS3::TuChoi));
        assert_eq!(kiem_quyen_ghi(&kho_minio(&may_chu_ghi(403, "SignatureDoesNotMatch").dia_chi()), &k, &vt), Err(LoiS3::SaiKhoa));
        assert_eq!(kiem_quyen_ghi(&kho_minio(&may_chu_ghi(404, "NoSuchBucket").dia_chi()), &k, &vt), Err(LoiS3::KhongCoBucket));
        let loi = kiem_quyen_ghi(&kho_minio(&may_chu_ghi(403, "AccessDenied").dia_chi()), &k, &vt).unwrap_err().chu();
        assert!(!loi.contains("SECRET-KHONG-DUOC-LO"));
    }

    #[test]
    fn trang_thai_khoa_phan_biet_da_luu_chi_phien_va_chua_co() {
        use crate::chung::luu_tru_s3::bi_mat::{luu_truy_cap_ma, luu_truy_cap_ma_phien, KhoPhien};
        let bm = KhoPhien::moi(Arc::new(KhoBoNho::default()));
        let k = kho_minio("http://10.0.0.5:9000");
        assert_eq!(trang_thai_khoa(&bm, &k), TrangThaiKhoa::Chua);
        luu_truy_cap_ma(&bm, "k1", "A", "S").unwrap();
        assert_eq!(trang_thai_khoa(&bm, &k), TrangThaiKhoa::DaLuu);
        luu_truy_cap_ma_phien(&bm, "k1", "A", "S").unwrap();
        assert_eq!(trang_thai_khoa(&bm, &k), TrangThaiKhoa::ChiPhien);
        assert!(TrangThaiKhoa::ChiPhien.co() && !TrangThaiKhoa::Chua.co());
        xoa_khoa(&bm, &k).unwrap();
        assert_eq!(trang_thai_khoa(&bm, &k), TrangThaiKhoa::Chua);
    }

    #[test]
    fn ma_moi_khong_trung() {
        let da = [kho_minio("http://a")];
        let m = ma_moi(&da);
        assert_eq!(m.len(), 8);
        assert_ne!(m, "k1");
    }

    #[test]
    fn dang_nhap_liet_ke_duoc_khong_duoc_va_loi() {
        let k = khoa("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO");
        let m = MayChuGia::chay(Arc::new(|_, _| (200, xml_bucket(&["b2", "b1"]))));
        assert_eq!(thu_dang_nhap(LoaiLuuTru::MinIo, &m.dia_chi(), &k), Ok(Some(vec!["b1".to_string(), "b2".to_string()])));
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>AccessDenied</Code></Error>".into())));
        assert_eq!(thu_dang_nhap(LoaiLuuTru::MinIo, &m.dia_chi(), &k), Ok(None), "AccessDenied vẫn cho lưu");
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())));
        assert_eq!(thu_dang_nhap(LoaiLuuTru::MinIo, &m.dia_chi(), &k), Err(LoiS3::SaiKhoa));
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>RequestTimeTooSkewed</Code></Error>".into())));
        assert_eq!(thu_dang_nhap(LoaiLuuTru::MinIo, &m.dia_chi(), &k), Err(LoiS3::LechGio));
        assert!(matches!(thu_dang_nhap(LoaiLuuTru::MinIo, "khong phai dia chi", &k), Err(LoiS3::CauHinh(_))));
        // Máy chủ tắt
        let dia_chi = { MayChuGia::chay(Arc::new(|_, _| (200, String::new()))).dia_chi() };
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(matches!(thu_dang_nhap(LoaiLuuTru::MinIo, &dia_chi, &k), Err(LoiS3::Mang(_))));
    }

    #[test]
    fn gcs_doi_ma_du_an_khi_liet_ke_thi_van_cho_luu_con_s3_thi_khong() {
        let k = khoa("GOOG1EXAMPLE", "bi-mat");
        let m = MayChuGia::chay(Arc::new(|_, _| (400, "<Error><Code>MissingSecurityHeader</Code></Error>".into())));
        let gcs = KhoDangNhap { loai: LoaiLuuTru::Gcs, dia_chi: String::new(), ..kho_minio("") };
        let url = Url::parse(&m.dia_chi()).unwrap();
        assert_eq!(thu_dang_nhap_tai(&gcs, &url, &k), Ok(None));
        let s3 = KhoDangNhap { loai: LoaiLuuTru::S3, ..gcs };
        assert!(matches!(thu_dang_nhap_tai(&s3, &url, &k), Err(LoiS3::Khac(400, _))));
    }

    #[test]
    fn vung_amazon_do_theo_bucket_roi_nho() {
        let m = MayChuGia::chay(Arc::new(|_, _| (301, "@dau x-amz-bucket-region: ap-southeast-1\n".into())));
        let url = Url::parse(&m.dia_chi()).unwrap();
        let k = khoa("AKIAEXAMPLE", "bi-mat");
        let s3 = KhoDangNhap { loai: LoaiLuuTru::S3, ..kho_minio("") };
        assert_eq!(vung_cho_bucket(&s3, "kho", None, &k, &url), Ok("ap-southeast-1".into()));
        assert_eq!(m.so_yeu_cau(), 1);
        assert_eq!(vung_cho_bucket(&s3, "kho", Some("eu-west-2"), &k, &url), Ok("eu-west-2".into()), "đã biết thì khỏi dò");
        assert_eq!(m.so_yeu_cau(), 1);
        assert_eq!(vung_cho_bucket(&kho_minio("http://a:9000"), "kho", None, &k, &url), Ok("us-east-1".into()));
        assert_eq!(vung_cho_bucket(&KhoDangNhap { loai: LoaiLuuTru::Gcs, ..s3 }, "kho", None, &k, &url), Ok("auto".into()));
        assert_eq!(m.so_yeu_cau(), 1, "RustFS và GCS không gọi dò vùng");
    }

    #[test]
    fn liet_ke_muc_cua_kho_rustfs_dung_bucket_va_tien_to() {
        let xml = "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>boc/a.pdf</Key><Size>5</Size></Contents><CommonPrefixes><Prefix>boc/con/</Prefix></CommonPrefixes></ListBucketResult>";
        let m = MayChuGia::chay(Arc::new(move |_, _| (200, xml.to_string())));
        let (vung, t) = liet_ke_muc(&kho_minio(&m.dia_chi()), &khoa("AKIAEXAMPLE", "bi-mat"), "kho", None, "boc", None).unwrap();
        assert_eq!((vung.as_str(), t.thu_muc.as_slice()), ("us-east-1", ["con".to_string()].as_slice()));
        assert_eq!(t.doi_tuong.len(), 1);
        let g = m.yeu_cau.lock().unwrap();
        assert_eq!(g[0].duong_dan, "/kho/");
        assert!(g[0].truy_van.contains("prefix=boc%2F") && g[0].truy_van.contains("delimiter=%2F"));
    }
}
