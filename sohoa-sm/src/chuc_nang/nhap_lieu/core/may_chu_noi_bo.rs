//! "Máy này làm máy chủ" chạy bằng Docker Desktop. Bấm "Cài đặt", dema4 tải mã nguồn soHoaSaoMai (mặc định nhánh
//! `local-lan` của `HipSayu/soHoaSaoMai`) từ GitHub về `nguon/`, rồi chạy
//! `docker compose -p nhaplieu -f docker-compose.local.yml up -d --build`. Docker dựng image (backend + giao diện web,
//! dịch vụ AI) và chạy cùng MongoDB, RustFS.
//!
//! Máy chủ chạy độc lập với dema4: container có `restart: unless-stopped` nên tắt dema4 thì máy chủ vẫn phục vụ
//! các máy khác, khởi động lại máy thì Docker Desktop bật lại. dema4 chỉ bật, tắt, cập nhật và xem trạng thái.
//!
//! Thư mục máy chủ do người dùng chọn (mặc định trong dữ liệu ứng dụng). File upload và file Sheet `.xlsx` nằm trong
//! `du_lieu/` của thư mục đó (bind mount). Cơ sở dữ liệu MongoDB và kho file RustFS nằm trong volume Docker
//! (`nhaplieu_mongo_data`, `nhaplieu_rustfs_data`): chạy trên thư mục Windows (bind mount qua lớp chia sẻ file của
//! Docker Desktop) thì MongoDB chậm, dễ lỗi, còn RustFS kẹt ở bước khởi tạo ổ ("waiting for storage_quorum").
//! Cập nhật mã nguồn hay dựng lại image đều không mất dữ liệu.
//!
//! Backend mở cổng web + UDP dò máy chủ ra mạng. MongoDB và RustFS (S3 + trang quản trị) chỉ mở ở `127.0.0.1` để
//! người quản trị xem trên chính máy chủ (MongoDB không có mật khẩu). Các khoá bí mật nằm trong `cau_hinh.json` của
//! máy này. dema4 truyền chúng cho compose qua biến môi trường, không ghi ra file `.env`.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Repo và nhánh chứa `docker-compose.local.yml`.
pub(crate) const REPO_MAC_DINH: &str = "HipSayu/soHoaSaoMai";
pub(crate) const NHANH_MAC_DINH: &str = "local-lan";
pub(crate) const CONG_WEB_MAC_DINH: u16 = 3000;
/// Cổng MongoDB / RustFS S3 / trang quản trị RustFS trên `127.0.0.1` của máy chủ. Tránh cổng quen (27017, 9000,
/// 9001) để không đụng MongoDB / MinIO cài sẵn trên máy.
pub(crate) const CONG_MONGO_MAC_DINH: u16 = 27018;
pub(crate) const CONG_S3_MAC_DINH: u16 = 9100;
pub(crate) const CONG_RUSTFS_WEB_MAC_DINH: u16 = 9101;
/// Volume Docker chứa cơ sở dữ liệu MongoDB.
pub(crate) const VOLUME_MONGO: &str = "nhaplieu_mongo_data";
/// Volume Docker chứa kho file RustFS.
pub(crate) const VOLUME_RUSTFS: &str = "nhaplieu_rustfs_data";
/// Bucket RustFS chứa file của các dự án.
pub(crate) const BUCKET: &str = "duan";
/// Cổng UDP backend trả lời tín hiệu dò máy chủ (khớp `do_tim` và `docker-compose.local.yml`).
pub(crate) const CONG_DO: u16 = 41234;
/// Trang tải Docker Desktop.
pub(crate) const TRANG_TAI_DOCKER: &str = "https://www.docker.com/products/docker-desktop/";
/// Tên project compose (container `nhaplieu-*`, volume `nhaplieu_*`).
const DU_AN: &str = "nhaplieu";
const FILE_COMPOSE: &str = "docker-compose.local.yml";
/// Mã nguồn tải về phải có đủ các file này mới dùng được.
const FILE_BAT_BUOC: [&str; 5] = [FILE_COMPOSE, "docker/local/backend.Dockerfile", "sao_mai_be/src/index.js", "sao_mai_fe/angular.json", "sao_mai_ai/Dockerfile"];
/// Thời gian chờ backend sẵn sàng sau `up` (MongoDB + AI phải lên trước).
const CHO_SAN_SANG: Duration = Duration::from_secs(300);
/// Thời gian chờ Docker Desktop khởi động.
const CHO_DOCKER: Duration = Duration::from_secs(180);

/// Thư mục máy chủ: `<gốc>/nguon` (mã nguồn), `<gốc>/du_lieu/{uploads,sheet}`, `<gốc>/nhat_ky`,
/// `<gốc>/cau_hinh.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThuMuc(pub PathBuf);

impl ThuMuc {
    /// Thư mục máy chủ đang dùng: thư mục người dùng đã chọn (ghi trong `may_chu_vi_tri.json`), chưa chọn thì
    /// thư mục mặc định trong dữ liệu ứng dụng.
    pub(crate) fn mac_dinh() -> Self {
        Self(doc_vi_tri(&tep_vi_tri()).unwrap_or_else(goc_mac_dinh))
    }
    pub(crate) fn nguon(&self) -> PathBuf {
        self.0.join("nguon")
    }
    pub(crate) fn sheet(&self) -> PathBuf {
        self.0.join("du_lieu").join("sheet")
    }
    /// File upload lưu local của backend.
    pub(crate) fn uploads(&self) -> PathBuf {
        self.0.join("du_lieu").join("uploads")
    }
    pub(crate) fn nhat_ky(&self) -> PathBuf {
        self.0.join("nhat_ky")
    }
    fn cau_hinh(&self) -> PathBuf {
        self.0.join("cau_hinh.json")
    }
    /// Bản mã nguồn đang cài (repo, nhánh, commit).
    fn ban_nguon(&self) -> PathBuf {
        self.0.join("nguon.json")
    }
}

/// Cấu hình riêng của máy chủ (khoá bí mật sinh một lần, tài khoản quản trị ban đầu, nguồn mã). Chỉ nằm trên máy này.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct CauHinhMayChu {
    pub cong_web: u16,
    pub jwt_secret: String,
    pub ai_key: String,
    pub admin_ten: String,
    /// Mật khẩu ban đầu của tài khoản quản trị (đổi trên web thì giá trị này không còn đúng).
    pub admin_mat_khau: String,
    /// Tài khoản RustFS (access key chữ hoa + số theo khuyến nghị RustFS, secret key hex).
    pub s3_access_key: String,
    pub s3_secret_key: String,
    /// Repo GitHub `chủ/tên` chứa mã nguồn; rỗng = `REPO_MAC_DINH`.
    pub repo: String,
    /// Nhánh; rỗng = `NHANH_MAC_DINH`.
    pub nhanh: String,
    /// Token GitHub (chỉ cần khi repo riêng tư); rỗng thì dùng biến môi trường `NHAPLIEU_GITHUB_TOKEN` nếu có.
    pub github_token: String,
    /// Cổng trên `127.0.0.1` (0 = mặc định): MongoDB, RustFS S3, trang quản trị RustFS.
    pub cong_mongo: u16,
    pub cong_s3: u16,
    pub cong_rustfs_web: u16,
    /// Khoá chung giữa backend và trình sửa bảng tính ONLYOFFICE (ký cấu hình mở file, lời gọi lưu file).
    pub office_jwt: String,
}

fn cong_hoac(c: u16, mac_dinh: u16) -> u16 {
    if c == 0 {
        mac_dinh
    } else {
        c
    }
}

fn hoac<'a>(s: &'a str, mac_dinh: &'a str) -> &'a str {
    let s = s.trim();
    if s.is_empty() {
        mac_dinh
    } else {
        s
    }
}

impl CauHinhMayChu {
    pub(crate) fn cong(&self) -> u16 {
        cong_hoac(self.cong_web, CONG_WEB_MAC_DINH)
    }
    pub(crate) fn cong_mongo(&self) -> u16 {
        cong_hoac(self.cong_mongo, CONG_MONGO_MAC_DINH)
    }
    pub(crate) fn cong_s3(&self) -> u16 {
        cong_hoac(self.cong_s3, CONG_S3_MAC_DINH)
    }
    pub(crate) fn cong_rustfs_web(&self) -> u16 {
        cong_hoac(self.cong_rustfs_web, CONG_RUSTFS_WEB_MAC_DINH)
    }
    /// Trang quản trị RustFS (đường dẫn `/` của cổng này là S3 API, không phải trang quản trị).
    pub(crate) fn trang_rustfs(&self) -> String {
        format!("http://127.0.0.1:{}/rustfs/console/", self.cong_rustfs_web())
    }
    /// Chuỗi kết nối MongoDB (MongoDB Compass / mongosh) trên máy chủ.
    pub(crate) fn chuoi_mongo(&self) -> String {
        format!("mongodb://127.0.0.1:{}/nhaplieu?directConnection=true", self.cong_mongo())
    }
    pub(crate) fn repo(&self) -> &str {
        hoac(&self.repo, REPO_MAC_DINH)
    }
    pub(crate) fn nhanh(&self) -> &str {
        hoac(&self.nhanh, NHANH_MAC_DINH)
    }
    fn token(&self) -> Option<String> {
        let t = self.github_token.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
        std::env::var("NHAPLIEU_GITHUB_TOKEN").ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// Đọc cấu hình; chưa có thì sinh khoá + mật khẩu mới và ghi lại. Cấu hình của bản cũ (gói zip) vẫn đọc được:
    /// giữ khoá và mật khẩu, bỏ các trường không còn dùng.
    pub(crate) fn doc_hoac_tao(td: &ThuMuc) -> Self {
        let mut cd: Self = fs::read(td.cau_hinh()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut doi = false;
        let mut dien = |o: &mut String, tao: &dyn Fn() -> String| {
            if o.is_empty() {
                *o = tao();
                doi = true;
            }
        };
        dien(&mut cd.jwt_secret, &|| ngau_nhien_hex(32));
        dien(&mut cd.ai_key, &|| ngau_nhien_hex(24));
        dien(&mut cd.admin_ten, &|| "admin".into());
        dien(&mut cd.admin_mat_khau, &mat_khau_moi);
        dien(&mut cd.s3_access_key, &khoa_truy_cap_moi);
        dien(&mut cd.s3_secret_key, &|| ngau_nhien_hex(20));
        dien(&mut cd.office_jwt, &|| ngau_nhien_hex(32));
        if doi {
            cd.ghi(td);
        }
        cd
    }

    pub(crate) fn ghi(&self, td: &ThuMuc) {
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let _ = crate::chung::ghi_file::ghi_an_toan(&td.cau_hinh(), b);
        }
    }
}

fn ngau_nhien(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    if getrandom::getrandom(&mut b).is_err() {
        // Không lấy được nguồn ngẫu nhiên của hệ điều hành (rất hiếm): trộn thời gian để không trả về toàn số 0
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        for (i, x) in b.iter_mut().enumerate() {
            *x = (t >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(31);
        }
    }
    b
}

fn ngau_nhien_hex(n: usize) -> String {
    ngau_nhien(n).iter().map(|b| format!("{b:02x}")).collect()
}

/// Access key RustFS: "NL" + 18 ký tự chữ hoa/số.
fn khoa_truy_cap_moi() -> String {
    const KT: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let duoi: String = ngau_nhien(18).iter().map(|x| KT[*x as usize % KT.len()] as char).collect();
    format!("NL{duoi}")
}

/// Mật khẩu 12 ký tự dễ đọc (bỏ 0/O, 1/l/I), luôn có cả chữ và số (backend yêu cầu).
pub(crate) fn mat_khau_moi() -> String {
    const CHU: &[u8] = b"abcdefghjkmnpqrstuvwxyz";
    const SO: &[u8] = b"23456789";
    let b = ngau_nhien(12);
    b.iter()
        .enumerate()
        .map(|(i, x)| match i {
            0..=3 | 8..=11 => CHU[*x as usize % CHU.len()] as char,
            _ => SO[*x as usize % SO.len()] as char,
        })
        .collect()
}

// ── Vị trí thư mục máy chủ ─────────────────────────────────────────────────────

/// Thư mục máy chủ mặc định (trong dữ liệu ứng dụng của dema4).
pub(crate) fn goc_mac_dinh() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join("nhap_lieu").join("may_chu")
}

/// File ghi thư mục máy chủ người dùng đã chọn (nằm ngoài thư mục máy chủ, để chuyển thư mục vẫn tìm lại được).
fn tep_vi_tri() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join("nhap_lieu").join("may_chu_vi_tri.json")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ViTri {
    thu_muc: PathBuf,
}

fn doc_vi_tri(tep: &Path) -> Option<PathBuf> {
    let v: ViTri = serde_json::from_slice(&fs::read(tep).ok()?).ok()?;
    v.thu_muc.is_absolute().then_some(v.thu_muc)
}

fn ghi_vi_tri(tep: &Path, thu_muc: &Path) -> Result<(), String> {
    let b = serde_json::to_vec_pretty(&ViTri { thu_muc: thu_muc.to_path_buf() }).map_err(|e| e.to_string())?;
    crate::chung::ghi_file::ghi_an_toan(tep, b).map_err(|e| format!("ghi {}: {e}", tep.display()))
}

/// So sánh đường dẫn kiểu Windows: không phân biệt hoa thường, `/` = `\`, bỏ `\` cuối.
fn chuan(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn nam_trong(con: &Path, cha: &Path) -> bool {
    let (con, cha) = (chuan(con), chuan(cha));
    con == cha || con.starts_with(&format!("{cha}\\"))
}

fn thu_muc_trong(p: &Path) -> bool {
    fs::read_dir(p).map(|mut d| d.next().is_none()).unwrap_or(true)
}

/// Thư mục máy chủ mới khi người dùng chọn `chon`: chính `chon` nếu trống (hoặc chưa có), không thì thư mục con
/// `nhaplieu_may_chu` trong đó.
pub(crate) fn dich_chuyen(cu: &ThuMuc, chon: &Path) -> Result<PathBuf, String> {
    if !chon.is_absolute() {
        return Err(format!("đường dẫn phải đầy đủ (có ổ đĩa): {}", chon.display()));
    }
    if chon.exists() && !chon.is_dir() {
        return Err(format!("{} không phải thư mục", chon.display()));
    }
    let moi = if thu_muc_trong(chon) { chon.to_path_buf() } else { chon.join("nhaplieu_may_chu") };
    if nam_trong(&moi, &cu.0) || nam_trong(&cu.0, &moi) {
        return Err(format!("thư mục mới không được trùng, nằm trong hoặc chứa thư mục đang dùng ({})", cu.0.display()));
    }
    if moi.exists() && !thu_muc_trong(&moi) {
        return Err(format!("{} đã có dữ liệu. Chọn thư mục trống", moi.display()));
    }
    Ok(moi)
}

/// Chuyển thư mục máy chủ (mã nguồn, cấu hình, file upload, Sheet, nhật ký) sang thư mục người dùng chọn,
/// rồi ghi lại vị trí vào `tep_vi_tri`. Máy chủ phải tắt và đã gỡ container trước (container giữ đường dẫn cũ).
/// Cùng ổ thì đổi tên (tức thì), khác ổ thì chép rồi xoá bản cũ.
pub(crate) fn chuyen_thu_muc(cu: &ThuMuc, chon: &Path, tep_vi_tri: &Path, bao: &dyn Fn(&str)) -> Result<ThuMuc, String> {
    let moi = dich_chuyen(cu, chon)?;
    if !cu.0.exists() {
        ghi_vi_tri(tep_vi_tri, &moi)?;
        return Ok(ThuMuc(moi));
    }
    if let Some(cha) = moi.parent() {
        fs::create_dir_all(cha).map_err(|e| format!("không tạo được {}: {e}", cha.display()))?;
    }
    if moi.exists() {
        fs::remove_dir(&moi).map_err(|e| format!("{}: {e}", moi.display()))?;
    }
    if fs::rename(&cu.0, &moi).is_ok() {
        if let Err(e) = ghi_vi_tri(tep_vi_tri, &moi) {
            let _ = fs::rename(&moi, &cu.0);
            return Err(e);
        }
        return Ok(ThuMuc(moi));
    }
    // Khác ổ đĩa (hoặc không đổi tên được): chép rồi xoá bản cũ
    bao("Đang chép dữ liệu sang thư mục mới…");
    let mut so_file = 0u64;
    if let Err(e) = chep_cay(&cu.0, &moi, &mut so_file, bao) {
        let _ = fs::remove_dir_all(&moi);
        return Err(format!("chép sang {} lỗi (thư mục cũ giữ nguyên): {e}", moi.display()));
    }
    ghi_vi_tri(tep_vi_tri, &moi)?;
    bao("Đang xoá thư mục cũ…");
    // Xoá không hết (file đang mở) thì để lại: dữ liệu đã nằm ở thư mục mới
    let _ = fs::remove_dir_all(&cu.0);
    Ok(ThuMuc(moi))
}

/// Chuyển thư mục máy chủ, ghi vị trí vào file vị trí của dema4.
pub(crate) fn chuyen_thu_muc_may_nay(cu: &ThuMuc, chon: &Path, bao: &dyn Fn(&str)) -> Result<ThuMuc, String> {
    chuyen_thu_muc(cu, chon, &tep_vi_tri(), bao)
}

fn chep_cay(tu: &Path, den: &Path, so_file: &mut u64, bao: &dyn Fn(&str)) -> Result<(), String> {
    fs::create_dir_all(den).map_err(|e| format!("{}: {e}", den.display()))?;
    for m in fs::read_dir(tu).map_err(|e| format!("{}: {e}", tu.display()))? {
        let m = m.map_err(|e| e.to_string())?;
        let loai = m.file_type().map_err(|e| e.to_string())?;
        let (a, b) = (m.path(), den.join(m.file_name()));
        if loai.is_dir() {
            chep_cay(&a, &b, so_file, bao)?;
        } else if loai.is_file() {
            fs::copy(&a, &b).map_err(|e| format!("{}: {e}", a.display()))?;
            *so_file += 1;
            if so_file.is_multiple_of(200) {
                bao(&format!("Đã chép {so_file} file…"));
            }
        }
    }
    Ok(())
}

// ── Mã nguồn từ GitHub ─────────────────────────────────────────────────────────

/// Bản mã nguồn đã tải (`nguon.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct BanNguon {
    pub repo: String,
    pub nhanh: String,
    pub sha: String,
}

impl BanNguon {
    /// Tên ngắn để hiển thị: `local-lan@1a2b3c4`.
    pub(crate) fn ten(&self) -> String {
        format!("{}@{}", self.nhanh, self.sha.get(..7).unwrap_or(&self.sha))
    }
}

fn doc_ban_nguon(td: &ThuMuc) -> Option<BanNguon> {
    let nguon = td.nguon();
    if !FILE_BAT_BUOC.iter().all(|f| nguon.join(f).is_file()) {
        return None;
    }
    fs::read(td.ban_nguon()).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Bản mã nguồn đang cài (`local-lan@1a2b3c4`), `None` nếu chưa cài.
pub(crate) fn phien_ban_da_cai(td: &ThuMuc) -> Option<String> {
    doc_ban_nguon(td).map(|b| b.ten())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn goi_github(a: &ureq::Agent, url: &str, token: Option<&str>) -> Result<ureq::http::Response<ureq::Body>, String> {
    let mut rq = a.get(url).header("User-Agent", "dema4-nhaplieu").header("Accept", "application/vnd.github+json");
    if let Some(t) = token {
        rq = rq.header("Authorization", format!("Bearer {t}"));
    }
    rq.call().map_err(|e| format!("không kết nối được GitHub: {e}"))
}

/// Lỗi dễ hiểu cho một trả lời lỗi của GitHub (đọc mã, số lượt gọi còn lại và thông báo của GitHub).
fn loi_github(r: &mut ureq::http::Response<ureq::Body>, cd: &CauHinhMayChu) -> String {
    let ma = r.status().as_u16();
    let con_luot = r.headers().get("x-ratelimit-remaining").and_then(|v| v.to_str().ok()).map(str::to_string);
    let than = r.body_mut().with_config().limit(64 * 1024).read_to_string().unwrap_or_default();
    let thong_diep = serde_json::from_str::<serde_json::Value>(&than)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_default();
    phan_loai_loi_github(ma, con_luot.as_deref(), &thong_diep, cd.token().is_some(), cd)
}

/// GitHub trả 403 cho cả hai trường hợp: hết lượt gọi (kèm `x-ratelimit-remaining: 0`) và token thiếu quyền
/// ("Resource not accessible by personal access token"). Repo riêng tư mà token không được chọn repo đó thì trả 404.
fn phan_loai_loi_github(ma: u16, con_luot: Option<&str>, thong_diep: &str, co_token: bool, cd: &CauHinhMayChu) -> String {
    let (repo, nhanh) = (cd.repo(), cd.nhanh());
    let het_luot = ma == 429 || (ma == 403 && (con_luot == Some("0") || thong_diep.to_lowercase().contains("rate limit")));
    let sua_token = format!(
        "Sửa token ở github.com/settings/personal-access-tokens: Repository access chọn {repo}, Permissions → Contents: Read-only"
    );
    match ma {
        _ if het_luot && co_token => "GitHub tạm từ chối (token đã dùng hết lượt gọi trong giờ): thử lại sau".into(),
        _ if het_luot => "GitHub tạm từ chối (máy này / mạng này hết 60 lượt gọi không token trong giờ): thử lại sau, hoặc nhập token GitHub".into(),
        401 => "GitHub từ chối token (sai, hết hạn hoặc đã bị thu hồi). Tạo token mới rồi dán lại vào ô Token GitHub".into(),
        403 if co_token => format!("token GitHub không có quyền đọc mã nguồn repo {repo} (GitHub: {thong_diep}). {sua_token}"),
        403 => format!("GitHub từ chối (mã 403: {thong_diep})"),
        404 | 422 if co_token => format!(
            "không thấy repo {repo} nhánh {nhanh} với token này: token chưa được cấp repo này, hoặc sai tên repo / nhánh. {sua_token}"
        ),
        404 | 422 => format!(
            "không thấy repo {repo} nhánh {nhanh} trên GitHub: repo đang riêng tư hoặc sai tên repo / nhánh. Repo riêng tư thì cần nhập token GitHub"
        ),
        _ if thong_diep.is_empty() => format!("GitHub trả mã {ma}"),
        _ => format!("GitHub trả mã {ma}: {thong_diep}"),
    }
}

/// Commit mới nhất của nhánh.
fn sha_moi_nhat(a: &ureq::Agent, cd: &CauHinhMayChu) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{}/commits/{}", cd.repo(), cd.nhanh());
    let mut r = goi_github(a, &url, cd.token().as_deref())?;
    if r.status().as_u16() != 200 {
        return Err(loi_github(&mut r, cd));
    }
    let t = r.body_mut().read_to_string().map_err(|e| format!("đọc trả lời GitHub: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&t).map_err(|_| "trả lời GitHub không phải JSON".to_string())?;
    v.get("sha").and_then(|s| s.as_str()).filter(|s| s.len() >= 7).map(str::to_string).ok_or_else(|| "trả lời GitHub thiếu mã commit".into())
}

/// Tải commit mới nhất của nhánh về `nguon/` (đã đúng commit đó thì không tải lại). `tien_do(đã tải, tổng byte nếu
/// biết)`. Trả về tên bản (`local-lan@1a2b3c4`).
pub(crate) fn tai_nguon(td: &ThuMuc, cd: &CauHinhMayChu, tien_do: &dyn Fn(u64, Option<u64>)) -> Result<String, String> {
    let a = agent();
    let sha = sha_moi_nhat(&a, cd)?;
    let ban = BanNguon { repo: cd.repo().to_string(), nhanh: cd.nhanh().to_string(), sha };
    if doc_ban_nguon(td).as_ref() == Some(&ban) {
        return Ok(ban.ten());
    }
    let zip = td.0.join("tai_ve").join("nguon.zip");
    let url = format!("https://api.github.com/repos/{}/zipball/{}", ban.repo, ban.sha);
    let kq = tai_file(&a, &url, cd, &zip, tien_do).and_then(|()| cai_nguon_tu_zip(td, &zip, &ban));
    let _ = fs::remove_file(&zip);
    kq
}

fn tai_file(a: &ureq::Agent, url: &str, cd: &CauHinhMayChu, dich: &Path, tien_do: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    let mut r = goi_github(a, url, cd.token().as_deref())?;
    if r.status().as_u16() != 200 {
        return Err(loi_github(&mut r, cd));
    }
    let tong = r.body().content_length();
    if let Some(cha) = dich.parent() {
        fs::create_dir_all(cha).map_err(|e| format!("{}: {e}", cha.display()))?;
    }
    let mut o = File::create(dich).map_err(|e| format!("{}: {e}", dich.display()))?;
    let mut doc = r.body_mut().with_config().limit(u64::MAX).reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut da = 0u64;
    let mut lan_bao = Instant::now();
    loop {
        let n = doc.read(&mut buf).map_err(|e| format!("tải mã nguồn gián đoạn: {e}"))?;
        if n == 0 {
            break;
        }
        o.write_all(&buf[..n]).map_err(|e| format!("ghi {}: {e}", dich.display()))?;
        da += n as u64;
        if lan_bao.elapsed() > Duration::from_millis(200) {
            tien_do(da, tong);
            lan_bao = Instant::now();
        }
    }
    tien_do(da, tong);
    if tong.is_some_and(|t| t != da) {
        return Err(format!("tải thiếu: {da}/{} byte", tong.unwrap_or(0)));
    }
    Ok(())
}

/// Giải nén zip mã nguồn của GitHub (mọi mục nằm trong một thư mục gốc `chủ-repo-sha/`) vào `nguon/`, thay bản cũ.
pub(crate) fn cai_nguon_tu_zip(td: &ThuMuc, zip: &Path, ban: &BanNguon) -> Result<String, String> {
    fs::create_dir_all(&td.0).map_err(|e| format!("không tạo được thư mục {}: {e}", td.0.display()))?;
    let moi = td.0.join("nguon.moi");
    let _ = fs::remove_dir_all(&moi);
    if let Err(e) = giai_nen_bo_thu_muc_goc(zip, &moi) {
        let _ = fs::remove_dir_all(&moi);
        return Err(e);
    }
    if let Some(thieu) = FILE_BAT_BUOC.iter().find(|f| !moi.join(f).is_file()) {
        let _ = fs::remove_dir_all(&moi);
        return Err(format!("mã nguồn tải về không chạy được bằng Docker (thiếu {thieu}). Kiểm tra repo/nhánh"));
    }
    let nguon = td.nguon();
    let cu = td.0.join("nguon.cu");
    let _ = fs::remove_dir_all(&cu);
    if nguon.exists() {
        fs::rename(&nguon, &cu).map_err(|e| format!("không thay được mã nguồn cũ (có file đang mở?): {e}"))?;
    }
    if let Err(e) = fs::rename(&moi, &nguon) {
        let _ = fs::rename(&cu, &nguon);
        return Err(format!("không đặt được mã nguồn mới vào {}: {e}", nguon.display()));
    }
    let _ = fs::remove_dir_all(&cu);
    let b = serde_json::to_vec_pretty(ban).map_err(|e| e.to_string())?;
    crate::chung::ghi_file::ghi_an_toan(&td.ban_nguon(), b).map_err(|e| format!("ghi {}: {e}", td.ban_nguon().display()))?;
    Ok(ban.ten())
}

fn giai_nen_bo_thu_muc_goc(zip: &Path, dich: &Path) -> Result<(), String> {
    let f = File::open(zip).map_err(|e| format!("không mở được {}: {e}", zip.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "file tải về không phải zip hợp lệ (hỏng hoặc tải chưa xong)".to_string())?;
    for i in 0..z.len() {
        let mut m = z.by_index(i).map_err(|e| format!("zip hỏng ở mục {i}: {e}"))?;
        // enclosed_name chặn đường dẫn thoát ra ngoài thư mục đích (../, đường dẫn tuyệt đối)
        let Some(ten) = m.enclosed_name() else { continue };
        let con: PathBuf = ten.components().skip(1).collect();
        if con.as_os_str().is_empty() {
            continue;
        }
        let ra = dich.join(con);
        if m.is_dir() {
            fs::create_dir_all(&ra).map_err(|e| format!("{}: {e}", ra.display()))?;
        } else {
            if let Some(cha) = ra.parent() {
                fs::create_dir_all(cha).map_err(|e| format!("{}: {e}", cha.display()))?;
            }
            let mut o = File::create(&ra).map_err(|e| format!("{}: {e}", ra.display()))?;
            std::io::copy(&mut m, &mut o).map_err(|e| format!("giải nén {}: {e}", ra.display()))?;
        }
    }
    Ok(())
}

// ── Docker ─────────────────────────────────────────────────────────────────────

/// Chương trình `docker` (CLI của Docker Desktop).
#[derive(Debug, Clone)]
pub(crate) struct Docker(pub PathBuf);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TinhTrangDocker {
    /// Không chạy được lệnh `docker`: chưa cài Docker Desktop.
    KhongCo,
    /// Có `docker` nhưng Docker Engine chưa chạy (Docker Desktop chưa mở).
    ChuaChay,
    SanSang,
}

impl Docker {
    /// Ưu tiên bản trong thư mục cài Docker Desktop: vừa cài xong thì PATH của dema4 (đang mở) chưa có `docker`.
    pub(crate) fn tim() -> Self {
        let cai = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Docker").join("Docker").join("resources").join("bin").join("docker.exe"));
        Self(cai.filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("docker")))
    }

    fn lenh(&self) -> Command {
        let mut c = Command::new(&self.0);
        c.stdin(Stdio::null());
        // docker tìm `docker-credential-desktop.exe` (cấu hình `credsStore: desktop` của Docker Desktop) và các plugin
        // theo PATH. dema4 mở trước khi cài Docker (hoặc PATH chưa cập nhật) thì PATH không có thư mục đó → kéo image
        // lỗi "docker-credential-desktop: executable file not found". Thêm thư mục chứa docker.exe vào đầu PATH.
        if let Some(thu_muc) = self.0.parent().filter(|p| !p.as_os_str().is_empty()) {
            let mut ds = vec![thu_muc.to_path_buf()];
            ds.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
            if let Ok(path) = std::env::join_paths(ds) {
                c.env("PATH", path);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c
    }

    pub(crate) fn tinh_trang(&self) -> TinhTrangDocker {
        match chay_co_han(self.lenh().args(["version", "--format", "{{.Server.Version}}"]), Duration::from_secs(20)) {
            Err(_) => TinhTrangDocker::KhongCo,
            Ok(Some(o)) if o.status.success() => TinhTrangDocker::SanSang,
            Ok(_) => TinhTrangDocker::ChuaChay,
        }
    }

    /// `docker compose` của project máy chủ, chạy trong thư mục mã nguồn, khoá bí mật truyền qua biến môi trường.
    fn compose(&self, td: &ThuMuc, cd: &CauHinhMayChu) -> Command {
        let mut c = self.lenh();
        c.current_dir(td.nguon()).args(["compose", "-p", DU_AN, "-f", FILE_COMPOSE]);
        // Không có terminal thì compose tự in tiến độ dạng dòng; đặt thêm cho chắc (bản cũ bỏ qua biến lạ)
        c.env("COMPOSE_PROGRESS", "plain").env("BUILDKIT_PROGRESS", "plain").env("COMPOSE_ANSI", "never");
        for (k, v) in bien_moi_truong(td, cd) {
            c.env(k, v);
        }
        c
    }
}

/// Biến `docker-compose.local.yml` cần (xem `docker/local/.env.example` của soHoaSaoMai).
pub(crate) fn bien_moi_truong(td: &ThuMuc, cd: &CauHinhMayChu) -> Vec<(&'static str, String)> {
    vec![
        ("CONG_WEB", cd.cong().to_string()),
        ("JWT_SECRET", cd.jwt_secret.clone()),
        ("AI_KEY", cd.ai_key.clone()),
        ("S3_ACCESS_KEY", cd.s3_access_key.clone()),
        ("S3_SECRET_KEY", cd.s3_secret_key.clone()),
        ("ADMIN_USERNAME", cd.admin_ten.clone()),
        ("ADMIN_PASSWORD", cd.admin_mat_khau.clone()),
        ("TEN_MAY", ten_may()),
        ("THU_MUC_SHEET", td.sheet().to_string_lossy().into_owned()),
        ("THU_MUC_UPLOADS", td.uploads().to_string_lossy().into_owned()),
        ("CONG_MONGO", cd.cong_mongo().to_string()),
        ("CONG_S3", cd.cong_s3().to_string()),
        ("CONG_RUSTFS_WEB", cd.cong_rustfs_web().to_string()),
        ("OFFICE_JWT", cd.office_jwt.clone()),
    ]
}

/// Mã nguồn đang cài đã mở cổng MongoDB / RustFS trên `127.0.0.1` và lưu file upload ra thư mục máy chủ chưa (bản
/// cài trước đó cần "Cập nhật").
pub(crate) fn nguon_co_truy_cap(td: &ThuMuc) -> bool {
    fs::read_to_string(td.nguon().join(FILE_COMPOSE)).is_ok_and(|s| s.contains("CONG_MONGO") && s.contains("THU_MUC_UPLOADS"))
}

/// Chạy lệnh, chờ tối đa `han`; quá hạn thì giết và trả `Ok(None)`. `Err` = không chạy được chương trình.
fn chay_co_han(c: &mut Command, han: Duration) -> std::io::Result<Option<Output>> {
    let mut con = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let bat_dau = Instant::now();
    loop {
        if con.try_wait()?.is_some() {
            return con.wait_with_output().map(Some);
        }
        if bat_dau.elapsed() > han {
            let _ = con.kill();
            let _ = con.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Chạy `docker compose <args>`, ghi toàn bộ đầu ra vào `nhat_ky/docker.log` và báo từng dòng qua `bao`.
fn chay_compose(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, args: &[&str], bao: &dyn Fn(&str)) -> Result<(), String> {
    let dir = td.nhat_ky();
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join("docker.log");
    let mut log = OpenOptions::new().create(true).append(true).open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let _ = writeln!(log, "\n== {} docker compose {} ==", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), args.join(" "));
    let mut con = dk
        .compose(td, cd)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("không chạy được docker ({}): {e}", dk.0.display()))?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut luong = Vec::new();
    if let Some(o) = con.stdout.take() {
        let tx = tx.clone();
        luong.push(std::thread::spawn(move || BufReader::new(o).lines().map_while(Result::ok).for_each(|d| drop(tx.send(d)))));
    }
    if let Some(e) = con.stderr.take() {
        let tx = tx.clone();
        luong.push(std::thread::spawn(move || BufReader::new(e).lines().map_while(Result::ok).for_each(|d| drop(tx.send(d)))));
    }
    drop(tx);
    let mut cuoi: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    for d in rx {
        let _ = writeln!(log, "{d}");
        let d = d.trim();
        if d.is_empty() {
            continue;
        }
        bao(d);
        if cuoi.len() == 8 {
            cuoi.pop_front();
        }
        cuoi.push_back(d.to_string());
    }
    for l in luong {
        let _ = l.join();
    }
    let st = con.wait().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        let _ = writeln!(log, "== kết thúc lỗi: {st} ==");
        Err(format!("docker compose {} lỗi:\n{}", args.first().unwrap_or(&""), cuoi.into_iter().collect::<Vec<_>>().join("\n")))
    }
}

/// Dựng (nếu cần) và chạy máy chủ, chờ tới khi web sẵn sàng. `dung_lai` = dựng lại image từ mã nguồn (sau khi tải
/// bản mới). Trả về cổng web.
pub(crate) fn khoi_dong(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, dung_lai: bool, bao: &dyn Fn(&str)) -> Result<u16, String> {
    if phien_ban_da_cai(td).is_none() {
        return Err("chưa tải mã nguồn máy chủ".into());
    }
    // Tạo sẵn để thư mục do người dùng sở hữu (Docker tự tạo thì có thể không ghi được)
    for d in [td.sheet(), td.uploads()] {
        fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    if nguon_co_truy_cap(td) {
        chep_volume_cu(dk, td, cd, bao)?;
    }
    let mut args = vec!["up", "-d", "--remove-orphans"];
    if dung_lai {
        args.push("--build");
    }
    chay_compose(dk, td, cd, &args, bao)?;
    bao("Đang chờ máy chủ sẵn sàng (cơ sở dữ liệu, dịch vụ AI)…");
    let goc = format!("http://127.0.0.1:{}", cd.cong());
    let bat_dau = Instant::now();
    let mut lan_xem = Instant::now();
    loop {
        match super::may_chu::kiem_tra(&goc) {
            Ok(()) => return Ok(cd.cong()),
            Err(e) if bat_dau.elapsed() > CHO_SAN_SANG => {
                return Err(format!("máy chủ chưa sẵn sàng sau {} giây: {e}. Bấm \"Xem nhật ký\" để xem lỗi", CHO_SAN_SANG.as_secs()))
            }
            Err(_) => {}
        }
        if lan_xem.elapsed() > Duration::from_secs(15) {
            lan_xem = Instant::now();
            if matches!(dich_vu_dang_chay(dk, td, cd), Ok(ds) if !ds.iter().any(|d| d == "backend")) {
                return Err("backend dừng ngay sau khi chạy. Bấm \"Xem nhật ký\" để xem lỗi".into());
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Image dùng để chép volume cũ sang thư mục (đã có sẵn trên máy vì máy chủ dùng nó; có `sh` + `cp`).
const IMAGE_CHEP: &str = "rustfs/rustfs:1.0.7";

/// Bản trước giữ file upload trong volume Docker `nhaplieu_uploads_data`; nay nằm ở thư mục máy chủ. Thư mục còn
/// trống mà volume cũ còn thì tắt máy chủ rồi chép sang (chỉ một lần: lần sau thư mục đã có dữ liệu). Volume cũ giữ
/// lại, xoá tay khi đã chắc: `docker volume rm nhaplieu_uploads_data`.
fn chep_volume_cu(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, bao: &dyn Fn(&str)) -> Result<(), String> {
    let mut da_tat = false;
    for (vol, dir) in [("nhaplieu_uploads_data", td.uploads())] {
        if !thu_muc_trong(&dir) {
            continue;
        }
        let co = chay_co_han(dk.lenh().args(["volume", "inspect", vol]), Duration::from_secs(30));
        if !matches!(co, Ok(Some(o)) if o.status.success()) {
            continue;
        }
        if !da_tat {
            // Chép lúc máy chủ đang ghi thì dữ liệu có thể lệch
            chay_compose(dk, td, cd, &["stop"], bao)?;
            da_tat = true;
        }
        bao(&format!("Đang chép dữ liệu cũ từ volume {vol} sang {}…", dir.display()));
        let mut c = dk.lenh();
        c.args(["run", "--rm", "--user", "0", "--entrypoint", "sh", "-v"])
            .arg(format!("{vol}:/tu:ro"))
            .arg("-v")
            .arg(format!("{}:/den", dir.display()))
            .args([IMAGE_CHEP, "-c", "cp -a /tu/. /den/"]);
        match chay_co_han(&mut c, Duration::from_secs(3600)) {
            Ok(Some(o)) if o.status.success() => {}
            Ok(Some(o)) => return Err(format!("chép volume {vol} lỗi: {}", String::from_utf8_lossy(&o.stderr).trim())),
            Ok(None) => return Err(format!("chép volume {vol} quá 1 giờ")),
            Err(e) => return Err(format!("không chạy được docker: {e}")),
        }
    }
    Ok(())
}

/// Tắt các container (giữ nguyên container và dữ liệu; bật lại nhanh).
pub(crate) fn dung(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, bao: &dyn Fn(&str)) -> Result<(), String> {
    chay_compose(dk, td, cd, &["stop"], bao)
}

/// Gỡ các container (giữ volume cơ sở dữ liệu và thư mục dữ liệu). Dùng trước khi chuyển thư mục máy chủ: container
/// giữ đường dẫn thư mục cũ, Docker khởi động lại thì nó sẽ ghi vào thư mục cũ.
pub(crate) fn go_container(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, bao: &dyn Fn(&str)) -> Result<(), String> {
    chay_compose(dk, td, cd, &["down"], bao)
}

/// Các dịch vụ của máy chủ đang chạy (`mongo`, `rustfs`, `ai`, `backend`).
pub(crate) fn dich_vu_dang_chay(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu) -> Result<Vec<String>, String> {
    let o = chay_co_han(dk.compose(td, cd).args(["ps", "--status", "running", "--services"]), Duration::from_secs(30))
        .map_err(|e| format!("không chạy được docker: {e}"))?
        .ok_or("docker không trả lời (quá 30 giây)")?;
    if !o.status.success() {
        let loi = String::from_utf8_lossy(&o.stderr);
        return Err(format!("docker compose ps lỗi: {}", loi.trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).lines().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string).collect())
}

/// Ghi nhật ký các container (500 dòng cuối mỗi dịch vụ) ra `nhat_ky/may_chu.log`; không lấy được thì trả
/// `nhat_ky/docker.log` (đầu ra các lần cài / bật / tắt).
pub(crate) fn xuat_nhat_ky(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu) -> PathBuf {
    let ra = td.nhat_ky().join("may_chu.log");
    if phien_ban_da_cai(td).is_some() {
        if let Ok(Some(o)) = chay_co_han(dk.compose(td, cd).args(["logs", "--no-color", "--timestamps", "--tail", "500"]), Duration::from_secs(60)) {
            if o.status.success() && fs::create_dir_all(td.nhat_ky()).is_ok() && fs::write(&ra, [o.stdout, o.stderr].concat()).is_ok() {
                return ra;
            }
        }
    }
    td.nhat_ky().join("docker.log")
}

/// Script PowerShell của cửa sổ terminal: lệnh `nl` = `docker compose` của máy chủ, in các lệnh hay dùng.
const SCRIPT_TERMINAL: &str = r#"[Console]::OutputEncoding = [Text.Encoding]::UTF8
$Host.UI.RawUI.WindowTitle = 'Máy chủ Nhập liệu - docker compose'
function nl { & $env:NHAPLIEU_DOCKER compose -p nhaplieu -f docker-compose.local.yml @args }
Write-Host ''
Write-Host 'Máy chủ Nhập liệu. Lệnh nl = docker compose của máy chủ (đã đặt sẵn khoá, thư mục):' -ForegroundColor Cyan
Write-Host '  nl ps                              trạng thái các dịch vụ (mongo, rustfs, ai, backend)'
Write-Host '  nl logs -f --tail 200              xem log tất cả, chạy liên tục (Ctrl+C để dừng)'
Write-Host '  nl logs -f --tail 200 rustfs       log một dịch vụ: rustfs / backend / ai / mongo'
Write-Host '  nl restart rustfs                  khởi động lại một dịch vụ'
Write-Host '  nl exec mongo mongosh nhaplieu     vào cơ sở dữ liệu (gõ exit để thoát)'
Write-Host '  docker stats                       CPU / RAM của các container'
Write-Host ''
if ($env:NHAPLIEU_THEO_DOI_LOG -eq '1') { nl logs -f --tail 200 }
"#;

/// Mở cửa sổ PowerShell ở thư mục mã nguồn, đặt sẵn biến môi trường của compose (khoá, thư mục, cổng) để gõ
/// `nl logs -f rustfs`, `nl ps`… `theo_doi_log` = chạy ngay `nl logs -f --tail 200`.
pub(crate) fn mo_terminal(dk: &Docker, td: &ThuMuc, cd: &CauHinhMayChu, theo_doi_log: bool) -> Result<(), String> {
    if phien_ban_da_cai(td).is_none() {
        return Err("chưa cài máy chủ".into());
    }
    fs::create_dir_all(td.nhat_ky()).map_err(|e| format!("{}: {e}", td.nhat_ky().display()))?;
    let script = td.nhat_ky().join("terminal.ps1");
    // PowerShell 5.1 đọc file không BOM theo bảng mã ANSI → hỏng chữ tiếng Việt
    fs::write(&script, [&b"\xEF\xBB\xBF"[..], SCRIPT_TERMINAL.as_bytes()].concat()).map_err(|e| format!("{}: {e}", script.display()))?;
    let mut c = Command::new("powershell.exe");
    // Lấy PATH đã có thư mục docker.exe (cho docker-credential-desktop)
    for (k, v) in dk.lenh().get_envs() {
        if let Some(v) = v {
            c.env(k, v);
        }
    }
    for (k, v) in bien_moi_truong(td, cd) {
        c.env(k, v);
    }
    c.env("NHAPLIEU_DOCKER", &dk.0).env("NHAPLIEU_THEO_DOI_LOG", if theo_doi_log { "1" } else { "0" });
    c.current_dir(td.nguon()).args(["-NoExit", "-NoLogo", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE: cửa sổ riêng
    }
    c.spawn().map(drop).map_err(|e| format!("không mở được PowerShell: {e}"))
}

/// Mở Docker Desktop (đã cài, chưa chạy).
pub(crate) fn mo_docker_desktop() -> Result<(), String> {
    let exe = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Docker").join("Docker").join("Docker Desktop.exe"));
    let exe = exe.filter(|p| p.is_file()).ok_or("không thấy Docker Desktop.exe trong Program Files. Hãy tự mở Docker Desktop")?;
    Command::new(&exe).spawn().map(drop).map_err(|e| format!("không mở được Docker Desktop: {e}"))
}

/// Chờ Docker Engine sẵn sàng (sau khi mở Docker Desktop).
pub(crate) fn cho_docker(dk: &Docker) -> bool {
    let bat_dau = Instant::now();
    while bat_dau.elapsed() < CHO_DOCKER {
        if dk.tinh_trang() == TinhTrangDocker::SanSang {
            return true;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    false
}

pub(crate) fn ten_may() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "may-chu".into())
}

/// IP LAN chính của máy này (đường ra mặc định), để báo các máy khác vào.
pub(crate) fn ip_lan() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thu_muc(ten: &str) -> ThuMuc {
        let d = std::env::temp_dir().join(format!("dema4_maychu_{ten}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        ThuMuc(d)
    }

    /// Zip giống zipball của GitHub: mọi mục nằm trong `HipSayu-soHoaSaoMai-<sha>/`.
    fn zip_gia(p: &Path, thieu: Option<&str>) {
        let f = File::create(p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.add_directory("HipSayu-soHoaSaoMai-abc1234/", o).unwrap();
        for ten in FILE_BAT_BUOC {
            if Some(ten) == thieu {
                continue;
            }
            z.start_file(format!("HipSayu-soHoaSaoMai-abc1234/{ten}"), o).unwrap();
            z.write_all(b"x").unwrap();
        }
        z.start_file("../ngoai.txt", o).unwrap();
        z.write_all(b"khong duoc ra ngoai").unwrap();
        z.finish().unwrap();
    }

    fn ban(sha: &str) -> BanNguon {
        BanNguon { repo: REPO_MAC_DINH.into(), nhanh: NHANH_MAC_DINH.into(), sha: sha.into() }
    }

    #[test]
    fn cai_nguon_bo_thu_muc_goc_va_cap_nhat_giu_du_lieu() {
        let td = thu_muc("nguon");
        fs::create_dir_all(&td.0).unwrap();
        let z = td.0.join("nguon.zip");
        zip_gia(&z, None);
        assert_eq!(phien_ban_da_cai(&td), None);
        assert_eq!(cai_nguon_tu_zip(&td, &z, &ban("abc1234def5678")).unwrap(), "local-lan@abc1234");
        assert!(td.nguon().join(FILE_COMPOSE).is_file(), "bỏ thư mục gốc của zipball");
        assert!(!td.0.join("ngoai.txt").exists(), "mục ../ không được thoát khỏi thư mục cài");
        // File Sheet nằm ngoài nguon/ → cập nhật không đụng tới
        fs::create_dir_all(td.sheet()).unwrap();
        fs::write(td.sheet().join("a.xlsx"), b"du lieu").unwrap();
        assert_eq!(cai_nguon_tu_zip(&td, &z, &ban("ffff000")).unwrap(), "local-lan@ffff000");
        assert_eq!(phien_ban_da_cai(&td).as_deref(), Some("local-lan@ffff000"));
        assert!(td.sheet().join("a.xlsx").exists());
        assert!(!td.0.join("nguon.moi").exists() && !td.0.join("nguon.cu").exists());
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn nguon_thieu_file_thi_tu_choi_va_giu_ban_cu() {
        let td = thu_muc("thieu");
        fs::create_dir_all(&td.0).unwrap();
        let tot = td.0.join("tot.zip");
        let hong = td.0.join("hong.zip");
        zip_gia(&tot, None);
        zip_gia(&hong, Some("docker/local/backend.Dockerfile"));
        cai_nguon_tu_zip(&td, &tot, &ban("1111111")).unwrap();
        let loi = cai_nguon_tu_zip(&td, &hong, &ban("2222222")).unwrap_err();
        assert!(loi.contains("backend.Dockerfile"), "{loi}");
        assert_eq!(phien_ban_da_cai(&td).as_deref(), Some("local-lan@1111111"), "bản cũ vẫn còn");
        fs::write(td.0.join("rac.zip"), b"khong phai zip").unwrap();
        assert!(cai_nguon_tu_zip(&td, &td.0.join("rac.zip"), &ban("3333333")).unwrap_err().contains("zip"));
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn cau_hinh_sinh_mot_lan_va_doc_duoc_ban_cu() {
        let td = thu_muc("cd");
        let a = CauHinhMayChu::doc_hoac_tao(&td);
        assert_eq!(a.jwt_secret.len(), 64);
        assert_eq!(a.cong(), CONG_WEB_MAC_DINH);
        assert_eq!((a.repo(), a.nhanh()), (REPO_MAC_DINH, NHANH_MAC_DINH));
        let b = CauHinhMayChu::doc_hoac_tao(&td);
        assert_eq!(a, b, "đọc lại không sinh khoá mới");
        // Tài khoản RustFS: access key chữ hoa + số (RustFS khuyên tránh ký tự đặc biệt), secret key hex
        assert!(a.s3_access_key.starts_with("NL") && a.s3_access_key.len() == 20);
        assert!(a.s3_access_key.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert_eq!(a.s3_secret_key.len(), 40);
        // Cấu hình của bản gói zip (có nguon_goi, chưa có S3) → giữ khoá + mật khẩu, bổ sung phần thiếu
        fs::write(
            td.cau_hinh(),
            format!(r#"{{"jwt_secret":"{}","admin_ten":"admin","admin_mat_khau":"cu12345678ab","nguon_goi":"http://x/goi.zip"}}"#, a.jwt_secret),
        )
        .unwrap();
        let c = CauHinhMayChu::doc_hoac_tao(&td);
        assert_eq!(c.jwt_secret, a.jwt_secret);
        assert_eq!(c.admin_mat_khau, "cu12345678ab");
        assert_eq!(c.s3_access_key.len(), 20);
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn bien_cho_compose_du_va_khong_rong() {
        let td = thu_muc("bien");
        let mut cd = CauHinhMayChu::doc_hoac_tao(&td);
        cd.cong_web = 3100;
        let b = bien_moi_truong(&td, &cd);
        for k in [
            "CONG_WEB",
            "JWT_SECRET",
            "AI_KEY",
            "S3_ACCESS_KEY",
            "S3_SECRET_KEY",
            "ADMIN_USERNAME",
            "ADMIN_PASSWORD",
            "TEN_MAY",
            "THU_MUC_SHEET",
            "THU_MUC_UPLOADS",
            "CONG_MONGO",
            "CONG_S3",
            "CONG_RUSTFS_WEB",
            "OFFICE_JWT",
        ] {
            let v = b.iter().find(|(t, _)| *t == k).map(|(_, v)| v.as_str());
            assert!(v.is_some_and(|v| !v.is_empty()), "thiếu {k}");
        }
        assert!(b.contains(&("CONG_WEB", "3100".into())));
        assert!(b.contains(&("THU_MUC_SHEET", td.sheet().to_string_lossy().into_owned())));
        assert!(b.contains(&("THU_MUC_UPLOADS", td.uploads().to_string_lossy().into_owned())));
        assert!(b.contains(&("CONG_MONGO", CONG_MONGO_MAC_DINH.to_string())));
        assert_eq!(cd.chuoi_mongo(), format!("mongodb://127.0.0.1:{CONG_MONGO_MAC_DINH}/nhaplieu?directConnection=true"));
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn chuyen_thu_muc_giu_du_lieu_va_nho_vi_tri() {
        let goc = thu_muc("chuyen");
        let cu = ThuMuc(goc.0.join("cu"));
        let tep = goc.0.join("vi_tri.json");
        fs::create_dir_all(cu.uploads().join("pdfs")).unwrap();
        fs::write(cu.uploads().join("pdfs").join("a.pdf"), b"file").unwrap();
        fs::create_dir_all(cu.sheet()).unwrap();
        fs::write(cu.sheet().join("a.xlsx"), b"sheet").unwrap();
        CauHinhMayChu::doc_hoac_tao(&cu);

        // Không được chọn chính nó, thư mục con của nó, hoặc đường dẫn tương đối
        assert!(dich_chuyen(&cu, &cu.0).is_err());
        assert!(dich_chuyen(&cu, &cu.0.join("du_lieu").join("x")).is_err());
        assert!(dich_chuyen(&cu, Path::new("tuong_doi")).is_err());
        // Thư mục chọn đã có file khác → tạo thư mục con nhaplieu_may_chu
        let co_file = goc.0.join("co_file");
        fs::create_dir_all(&co_file).unwrap();
        fs::write(co_file.join("khac.txt"), b"x").unwrap();
        assert_eq!(dich_chuyen(&cu, &co_file).unwrap(), co_file.join("nhaplieu_may_chu"));

        let moi = chuyen_thu_muc(&cu, &goc.0.join("moi"), &tep, &|_| {}).unwrap();
        assert_eq!(moi.0, goc.0.join("moi"));
        assert!(!cu.0.exists(), "cùng ổ: đổi tên, không để lại bản cũ");
        assert_eq!(fs::read(moi.uploads().join("pdfs").join("a.pdf")).unwrap(), b"file");
        assert_eq!(fs::read(moi.sheet().join("a.xlsx")).unwrap(), b"sheet");
        assert!(moi.cau_hinh().is_file());
        assert_eq!(doc_vi_tri(&tep), Some(moi.0.clone()));

        // Chép (đường khác ổ đĩa đi qua đây)
        let mut n = 0;
        chep_cay(&moi.0, &goc.0.join("ban_chep"), &mut n, &|_| {}).unwrap();
        assert_eq!(n, 3);
        assert!(goc.0.join("ban_chep").join("du_lieu").join("uploads").join("pdfs").join("a.pdf").is_file());

        // Chưa có thư mục máy chủ (chưa cài) → chỉ ghi vị trí
        let chua = ThuMuc(goc.0.join("chua_cai"));
        let m2 = chuyen_thu_muc(&chua, &goc.0.join("dich2"), &tep, &|_| {}).unwrap();
        assert_eq!(doc_vi_tri(&tep), Some(m2.0));
        let _ = fs::remove_dir_all(&goc.0);
    }

    #[test]
    fn lenh_docker_them_thu_muc_docker_vao_path() {
        let thu_muc = std::env::temp_dir().join("dema4_docker_bin");
        let c = Docker(thu_muc.join("docker.exe")).lenh();
        let path = c.get_envs().find(|(k, _)| *k == "PATH").and_then(|(_, v)| v).expect("đặt PATH");
        assert_eq!(std::env::split_paths(path).next(), Some(thu_muc), "thư mục docker.exe đứng đầu PATH");
        // `docker` trần (tìm theo PATH) thì không đụng PATH
        assert!(Docker(PathBuf::from("docker")).lenh().get_envs().all(|(k, _)| k != "PATH"));
    }

    #[test]
    fn khong_co_docker() {
        let dk = Docker(PathBuf::from("khong-co-chuong-trinh-docker-nay.exe"));
        assert_eq!(dk.tinh_trang(), TinhTrangDocker::KhongCo);
        let td = thu_muc("khongdocker");
        assert!(khoi_dong(&dk, &td, &CauHinhMayChu::default(), false, &|_| {}).unwrap_err().contains("chưa tải"));
        assert_eq!(xuat_nhat_ky(&dk, &td, &CauHinhMayChu::default()), td.nhat_ky().join("docker.log"));
    }

    #[test]
    fn loi_github_phan_biet_het_luot_va_thieu_quyen() {
        let cd = CauHinhMayChu { github_token: "github_pat_x".into(), ..Default::default() };
        let khong = CauHinhMayChu::default();
        // Token thiếu quyền Contents: 403 nhưng vẫn còn lượt → không được báo "vượt giới hạn"
        let l = phan_loai_loi_github(403, Some("4999"), "Resource not accessible by personal access token", true, &cd);
        assert!(l.contains("không có quyền") && l.contains("Contents: Read-only") && !l.contains("lượt"), "{l}");
        // Hết lượt thật
        assert!(phan_loai_loi_github(403, Some("0"), "API rate limit exceeded", false, &khong).contains("60 lượt"));
        assert!(phan_loai_loi_github(429, None, "", true, &cd).contains("hết lượt"));
        // Token sai / đã thu hồi
        assert!(phan_loai_loi_github(401, Some("59"), "Bad credentials", true, &cd).contains("thu hồi"));
        // Repo riêng tư: có token mà token không được cấp repo → 404
        let l = phan_loai_loi_github(404, Some("4999"), "Not Found", true, &cd);
        assert!(l.contains("chưa được cấp repo") && l.contains(REPO_MAC_DINH), "{l}");
        assert!(phan_loai_loi_github(404, Some("59"), "Not Found", false, &khong).contains("cần nhập token"));
        assert_eq!(phan_loai_loi_github(500, None, "", false, &khong), "GitHub trả mã 500");
    }

    #[test]
    fn mat_khau_co_chu_va_so() {
        for _ in 0..50 {
            let m = mat_khau_moi();
            assert_eq!(m.len(), 12);
            assert!(m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(|c| c.is_ascii_alphabetic()));
        }
    }

    /// Chỉ cần mạng: commit mới nhất của nhánh mặc định trên GitHub (repo phải công khai, hoặc đặt
    /// `NHAPLIEU_GITHUB_TOKEN`). `cargo test --release -- --ignored --nocapture github_co_nhanh_mac_dinh`
    #[test]
    #[ignore = "cần mạng"]
    fn github_co_nhanh_mac_dinh() {
        let sha = sha_moi_nhat(&agent(), &CauHinhMayChu::default()).expect("đọc commit");
        println!("{NHANH_MAC_DINH}@{sha}");
        // Tải + giải nén mã nguồn thật; lần hai cùng commit thì không tải lại
        let td = thu_muc("github");
        let t = Instant::now();
        let pb = tai_nguon(&td, &CauHinhMayChu::default(), &|_, _| {}).expect("tải mã nguồn");
        println!("tải {pb} sau {:?}", t.elapsed());
        assert!(pb.ends_with(&sha[..7]));
        assert!(td.nguon().join("docker/local/kiem-tra.mjs").is_file());
        let t = Instant::now();
        assert_eq!(tai_nguon(&td, &CauHinhMayChu::default(), &|_, _| panic!("không được tải lại")).unwrap(), pb);
        assert!(t.elapsed() < Duration::from_secs(10));
        let _ = fs::remove_dir_all(&td.0);
    }

    /// Đầu cuối trên máy có Docker Desktop đang chạy: tải mã nguồn → dựng + chạy (cổng 3077) → health, đăng nhập
    /// quản trị ban đầu, dò LAN → tắt. Lần đầu dựng image mất 10–20 phút.
    /// `cargo test --release -- --ignored --nocapture may_chu_docker_dau_cuoi`
    #[test]
    #[ignore = "cần mạng + Docker Desktop"]
    fn may_chu_docker_dau_cuoi() {
        let td = ThuMuc(std::env::temp_dir().join("dema4_maychu_docker"));
        let dk = Docker::tim();
        assert_eq!(dk.tinh_trang(), TinhTrangDocker::SanSang, "Docker Desktop phải đang chạy");
        let mut cd = CauHinhMayChu::doc_hoac_tao(&td);
        cd.cong_web = 3077;
        cd.ghi(&td);
        let t = Instant::now();
        let pb = tai_nguon(&td, &cd, &|_, _| {}).expect("tải mã nguồn");
        println!("mã nguồn {pb} sau {:?}", t.elapsed());
        let t = Instant::now();
        let cong = match khoi_dong(&dk, &td, &cd, true, &|d| println!("  {d}")) {
            Ok(c) => c,
            Err(e) => {
                println!("{}", fs::read_to_string(xuat_nhat_ky(&dk, &td, &cd)).unwrap_or_default());
                panic!("khởi động: {e}");
            }
        };
        println!("chạy ở cổng {cong} sau {:?}", t.elapsed());
        let ds = dich_vu_dang_chay(&dk, &td, &cd).unwrap();
        for d in ["mongo", "rustfs", "ai", "backend"] {
            assert!(ds.iter().any(|x| x == d), "{d} chưa chạy: {ds:?}");
        }
        let goc = format!("http://127.0.0.1:{cong}");
        let a: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut r = a
            .post(format!("{goc}/api/auth/login"))
            .header("Content-Type", "application/json")
            .send(serde_json::json!({ "username": cd.admin_ten, "password": cd.admin_mat_khau }).to_string())
            .expect("POST đăng nhập");
        assert_eq!(r.status().as_u16(), 200, "đăng nhập: {}", r.body_mut().read_to_string().unwrap_or_default());
        println!("đăng nhập quản trị OK");
        // Truy cập nội bộ trên máy chủ: MongoDB, RustFS S3 + trang quản trị ở 127.0.0.1
        let tcp = |c: u16| std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], c).into(), Duration::from_secs(3)).is_ok();
        assert!(tcp(cd.cong_mongo()), "MongoDB phải mở ở 127.0.0.1:{}", cd.cong_mongo());
        let r = a.get(format!("http://127.0.0.1:{}/health", cd.cong_s3())).call().expect("RustFS S3");
        assert_eq!(r.status().as_u16(), 200, "RustFS /health");
        let r = a.get(cd.trang_rustfs()).call().expect("trang quản trị RustFS");
        assert_eq!(r.status().as_u16(), 200, "trang quản trị RustFS {}", cd.trang_rustfs());
        println!("truy cập nội bộ OK");
        let ds = super::super::do_tim::do_tim(Duration::from_millis(1500));
        println!("dò LAN: {ds:?}");
        assert!(ds.iter().any(|m| m.cong == cong), "phải dò thấy máy chủ qua UDP {CONG_DO}");
        dung(&dk, &td, &cd, &|_| {}).expect("tắt");
        assert!(dich_vu_dang_chay(&dk, &td, &cd).unwrap().is_empty());
        println!("tắt OK (CSDL, kho file còn trong volume {VOLUME_MONGO}, {VOLUME_RUSTFS}; xoá hẳn: docker compose -p nhaplieu down -v)");
    }
}
