//! "Máy này làm máy chủ": cài gói máy chủ Nhập liệu (Node + MongoDB + Python/AI + backend + giao diện web) vào thư
//! mục dữ liệu app rồi chạy ba tiến trình con trong lúc dema4 mở. Các máy khác trong LAN vào `http://<IP>:<cổng>/`
//! hoặc tự dò thấy máy này (backend trả lời tín hiệu dò UDP).
//!
//! Gói (`nhaplieu-may-chu-win-x64.zip`, dựng bằng tools/may-chu/dong-goi.ps1 của soHoaSaoMai) giải nén vào `app/`;
//! dữ liệu (MongoDB, file upload, file Sheet .xlsx) nằm riêng trong `du_lieu/` nên cập nhật gói không mất dữ liệu.
//! Tiến trình con gắn vào một Job Object "kill on close": dema4 tắt (kể cả bị tắt ngang) thì máy chủ dừng theo.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) const TEN_GOI: &str = "nhaplieu-may-chu-win-x64.zip";
/// Gói máy chủ phát hành trên dema4 dưới tag cố định `nhaplieu-may-chu` (bản prerelease để không chen vào
/// `releases/latest` mà app dùng kiểm tra cập nhật). Mỗi lần phát hành ghi đè file cùng tên.
pub(crate) const NGUON_GOI_MAC_DINH: &str = "https://github.com/quangtv1/dema4/releases/download/nhaplieu-may-chu/nhaplieu-may-chu-win-x64.zip";
pub(crate) const CONG_WEB_MAC_DINH: u16 = 3000;
/// MongoDB riêng của máy chủ (khác cổng mặc định 27017 để không đụng MongoDB khác đã cài trên máy).
const CONG_MONGO: u16 = 27018;
/// Dịch vụ AI: config.setting.json trong gói trỏ `http://127.0.0.1:8001/api/ocr/run`.
const CONG_AI: u16 = 8001;
/// Cổng UDP backend trả lời tín hiệu dò máy chủ (khớp `do_tim`).
pub(crate) const CONG_DO: u16 = 41234;
const TEN_CSDL: &str = "nhaplieu";

/// Các file bắt buộc phải có trong gói.
const FILE_BAT_BUOC: [&str; 7] =
    ["node/node.exe", "mongodb/mongod.exe", "python/python.exe", "be/src/index.js", "fe/index.html", "ai/main.py", "phien-ban.json"];

/// Thư mục máy chủ: `<gốc>/app` (chương trình), `<gốc>/du_lieu/...`, `<gốc>/nhat_ky`, `<gốc>/cau_hinh.json`.
#[derive(Debug, Clone)]
pub(crate) struct ThuMuc(pub PathBuf);

impl ThuMuc {
    pub(crate) fn mac_dinh() -> Self {
        Self(crate::chung::du_lieu_an::goc_du_lieu().join("nhap_lieu").join("may_chu"))
    }
    pub(crate) fn app(&self) -> PathBuf {
        self.0.join("app")
    }
    pub(crate) fn du_lieu(&self) -> PathBuf {
        self.0.join("du_lieu")
    }
    fn mongo(&self) -> PathBuf {
        self.du_lieu().join("mongo")
    }
    fn uploads(&self) -> PathBuf {
        self.du_lieu().join("uploads")
    }
    pub(crate) fn sheet(&self) -> PathBuf {
        self.du_lieu().join("sheet")
    }
    pub(crate) fn nhat_ky(&self) -> PathBuf {
        self.0.join("nhat_ky")
    }
    fn cau_hinh(&self) -> PathBuf {
        self.0.join("cau_hinh.json")
    }
}

/// Cấu hình riêng của máy chủ (khoá bí mật sinh một lần, tài khoản quản trị ban đầu). Chỉ nằm trên máy này.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct CauHinhMayChu {
    pub cong_web: u16,
    pub jwt_secret: String,
    pub ai_key: String,
    pub admin_ten: String,
    /// Mật khẩu ban đầu của tài khoản quản trị (đổi trên web thì giá trị này không còn đúng).
    pub admin_mat_khau: String,
    /// Địa chỉ tải gói máy chủ (nút "Tải và cài đặt"); rỗng = `NGUON_GOI_MAC_DINH`.
    pub nguon_goi: String,
}

impl CauHinhMayChu {
    /// Địa chỉ tải gói đang dùng.
    pub(crate) fn nguon(&self) -> &str {
        let s = self.nguon_goi.trim();
        if s.is_empty() {
            NGUON_GOI_MAC_DINH
        } else {
            s
        }
    }

    /// Đặt địa chỉ tải gói; trùng mặc định hoặc rỗng thì lưu rỗng (đổi mặc định ở bản sau vẫn theo được).
    pub(crate) fn dat_nguon(&mut self, nhap: &str) {
        let s = nhap.trim();
        self.nguon_goi = if s == NGUON_GOI_MAC_DINH { String::new() } else { s.to_string() };
    }

    pub(crate) fn cong(&self) -> u16 {
        if self.cong_web == 0 {
            CONG_WEB_MAC_DINH
        } else {
            self.cong_web
        }
    }

    /// Đọc cấu hình; chưa có thì sinh khoá + mật khẩu mới và ghi lại.
    pub(crate) fn doc_hoac_tao(td: &ThuMuc) -> Self {
        let mut cd: Self = fs::read(td.cau_hinh()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut doi = false;
        if cd.jwt_secret.is_empty() {
            cd.jwt_secret = ngau_nhien_hex(32);
            doi = true;
        }
        if cd.ai_key.is_empty() {
            cd.ai_key = ngau_nhien_hex(24);
            doi = true;
        }
        if cd.admin_ten.is_empty() {
            cd.admin_ten = "admin".into();
            doi = true;
        }
        if cd.admin_mat_khau.is_empty() {
            cd.admin_mat_khau = mat_khau_moi();
            doi = true;
        }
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

/// Phiên bản gói đang cài (`app/phien-ban.json`), `None` nếu chưa cài.
pub(crate) fn phien_ban_da_cai(td: &ThuMuc) -> Option<String> {
    let app = td.app();
    if !FILE_BAT_BUOC.iter().all(|f| app.join(f).is_file()) {
        return None;
    }
    let b = fs::read(app.join("phien-ban.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).ok()?;
    Some(v.get("phien_ban").and_then(|x| x.as_str()).unwrap_or("?").to_string())
}

// ── Cài gói ────────────────────────────────────────────────────────────────────

/// Giải nén gói `zip` vào `app/` (thay bản cũ). `tien_do(đã, tổng)` theo số mục trong zip.
/// Máy chủ phải đang tắt (file của bản cũ không bị khoá).
pub(crate) fn cai_tu_zip(td: &ThuMuc, zip: &Path, tien_do: &dyn Fn(u64, u64)) -> Result<String, String> {
    fs::create_dir_all(&td.0).map_err(|e| format!("không tạo được thư mục {}: {e}", td.0.display()))?;
    let moi = td.0.join("app.moi");
    let _ = fs::remove_dir_all(&moi);
    giai_nen(zip, &moi, tien_do)?;
    if let Some(thieu) = FILE_BAT_BUOC.iter().find(|f| !moi.join(f).is_file()) {
        let _ = fs::remove_dir_all(&moi);
        return Err(format!("File này không phải gói máy chủ Nhập liệu (thiếu {thieu})"));
    }
    let app = td.app();
    let cu = td.0.join("app.cu");
    let _ = fs::remove_dir_all(&cu);
    if app.exists() {
        fs::rename(&app, &cu).map_err(|e| format!("không thay được bản cũ (máy chủ còn chạy hoặc file đang mở?): {e}"))?;
    }
    if let Err(e) = fs::rename(&moi, &app) {
        let _ = fs::rename(&cu, &app);
        return Err(format!("không đặt được bản mới vào {}: {e}", app.display()));
    }
    let _ = fs::remove_dir_all(&cu);
    phien_ban_da_cai(td).ok_or_else(|| "đã giải nén nhưng không đọc được phiên bản gói".into())
}

fn giai_nen(zip: &Path, dich: &Path, tien_do: &dyn Fn(u64, u64)) -> Result<(), String> {
    let f = File::open(zip).map_err(|e| format!("không mở được {}: {e}", zip.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "file không phải zip hợp lệ (hỏng hoặc tải chưa xong)".to_string())?;
    let tong = z.len() as u64;
    for i in 0..z.len() {
        let mut m = z.by_index(i).map_err(|e| format!("zip hỏng ở mục {i}: {e}"))?;
        // enclosed_name chặn đường dẫn thoát ra ngoài thư mục đích (../, đường dẫn tuyệt đối)
        let Some(ten) = m.enclosed_name() else { continue };
        let ra = dich.join(ten);
        if m.is_dir() {
            fs::create_dir_all(&ra).map_err(|e| format!("{}: {e}", ra.display()))?;
        } else {
            if let Some(cha) = ra.parent() {
                fs::create_dir_all(cha).map_err(|e| format!("{}: {e}", cha.display()))?;
            }
            let mut o = File::create(&ra).map_err(|e| format!("{}: {e}", ra.display()))?;
            std::io::copy(&mut m, &mut o).map_err(|e| format!("giải nén {}: {e}", ra.display()))?;
        }
        if i % 200 == 0 || i as u64 + 1 == tong {
            tien_do(i as u64 + 1, tong);
        }
    }
    Ok(())
}

/// Tải gói từ `url` về `dich`; có file `<url>.sha256` thì kiểm tra mã băm. `tien_do(đã tải, tổng byte nếu biết)`.
pub(crate) fn tai_goi(url: &str, dich: &Path, tien_do: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut r = agent.get(url).call().map_err(|e| format!("không tải được gói: {e}"))?;
    if r.status().as_u16() != 200 {
        return Err(format!("máy chủ tải gói trả mã {} ({url})", r.status().as_u16()));
    }
    let tong = r.body().content_length();
    if let Some(cha) = dich.parent() {
        let _ = fs::create_dir_all(cha);
    }
    let tam = dich.with_extension("part");
    let mut o = File::create(&tam).map_err(|e| format!("{}: {e}", tam.display()))?;
    let mut doc = r.body_mut().with_config().limit(u64::MAX).reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut da = 0u64;
    let mut bam = <sha2::Sha256 as sha2::Digest>::new();
    let mut lan_bao = Instant::now();
    loop {
        let n = doc.read(&mut buf).map_err(|e| format!("tải gián đoạn: {e}"))?;
        if n == 0 {
            break;
        }
        o.write_all(&buf[..n]).map_err(|e| format!("ghi {}: {e}", tam.display()))?;
        sha2::Digest::update(&mut bam, &buf[..n]);
        da += n as u64;
        if lan_bao.elapsed() > Duration::from_millis(200) {
            tien_do(da, tong);
            lan_bao = Instant::now();
        }
    }
    drop(o);
    tien_do(da, tong);
    if tong.is_some_and(|t| t != da) {
        return Err(format!("tải thiếu: {da}/{} byte", tong.unwrap_or(0)));
    }
    // Mã băm (nếu nơi phát hành có kèm): "<hex>  <tên file>"
    if let Ok(mut h) = agent.get(format!("{url}.sha256")).call() {
        if h.status().as_u16() == 200 {
            if let Ok(t) = h.body_mut().read_to_string() {
                let mong = t.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
                let thuc: String = sha2::Digest::finalize(bam).iter().map(|b| format!("{b:02x}")).collect();
                if mong.len() == 64 && mong != thuc {
                    let _ = fs::remove_file(&tam);
                    return Err("gói tải về sai mã băm SHA-256 (hỏng hoặc bị thay đổi)".into());
                }
            }
        }
    }
    fs::rename(&tam, dich).map_err(|e| format!("{}: {e}", dich.display()))
}

// ── Chạy máy chủ ───────────────────────────────────────────────────────────────

/// Ba tiến trình con đang chạy; `Drop` dừng tất cả.
pub(crate) struct DangChay {
    con: Vec<(&'static str, Child)>,
    pub cong_web: u16,
}

impl DangChay {
    /// Tên tiến trình đã tự thoát (máy chủ hỏng), nếu có.
    pub(crate) fn tien_trinh_da_thoat(&mut self) -> Option<String> {
        self.con.iter_mut().find_map(|(ten, c)| match c.try_wait() {
            Ok(Some(st)) => Some(format!("{ten} đã dừng ({st})")),
            _ => None,
        })
    }

    /// Dừng theo thứ tự backend → AI → MongoDB.
    pub(crate) fn dung(&mut self) {
        for (_, c) in self.con.iter_mut().rev() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.con.clear();
    }
}

impl Drop for DangChay {
    fn drop(&mut self) {
        self.dung();
    }
}

fn cong_trong(dia_chi: &str) -> bool {
    TcpListener::bind(dia_chi).is_ok()
}

fn cho_cong(cong: u16, con: &mut Child, ten: &str, toi_da: Duration) -> Result<(), String> {
    let bat_dau = Instant::now();
    let dc: SocketAddr = ([127, 0, 0, 1], cong).into();
    loop {
        if TcpStream::connect_timeout(&dc, Duration::from_millis(300)).is_ok() {
            return Ok(());
        }
        if let Ok(Some(st)) = con.try_wait() {
            return Err(format!("{ten} dừng ngay khi khởi động ({st}) — xem nhật ký"));
        }
        if bat_dau.elapsed() > toi_da {
            return Err(format!("{ten} không lên sau {} giây — xem nhật ký", toi_da.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn nhat_ky(td: &ThuMuc, ten: &str) -> Result<(Stdio, Stdio), String> {
    let dir = td.nhat_ky();
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join(format!("{ten}.log"));
    let f = OpenOptions::new().create(true).append(true).open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let f2 = f.try_clone().map_err(|e| e.to_string())?;
    Ok((Stdio::from(f), Stdio::from(f2)))
}

fn lenh(exe: PathBuf, cwd: &Path) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(cwd).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn chay(c: &mut Command, ten: &str) -> Result<Child, String> {
    let con = c.spawn().map_err(|e| format!("không chạy được {ten}: {e}"))?;
    gan_vao_job(&con);
    Ok(con)
}

/// Khởi động MongoDB → dịch vụ AI → backend. Trả về khi backend đã mở cổng web.
pub(crate) fn khoi_dong(td: &ThuMuc, cd: &CauHinhMayChu) -> Result<DangChay, String> {
    let app = td.app();
    if phien_ban_da_cai(td).is_none() {
        return Err("chưa cài gói máy chủ".into());
    }
    let cong = cd.cong();
    for (dc, ten) in [(format!("0.0.0.0:{cong}"), "web"), (format!("127.0.0.1:{CONG_MONGO}"), "MongoDB"), (format!("127.0.0.1:{CONG_AI}"), "dịch vụ AI")] {
        if !cong_trong(&dc) {
            return Err(format!("cổng {} ({ten}) đang bị chương trình khác dùng", dc.rsplit(':').next().unwrap_or("")));
        }
    }
    for d in [td.mongo(), td.uploads(), td.sheet()] {
        fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let mut dang = DangChay { con: Vec::new(), cong_web: cong };

    // MongoDB: chỉ nghe 127.0.0.1 — máy khác không vào thẳng cơ sở dữ liệu được
    let (o, e) = nhat_ky(td, "mongod")?;
    let mut m = lenh(app.join("mongodb/mongod.exe"), &app);
    m.args(["--dbpath"]).arg(td.mongo()).args(["--port", &CONG_MONGO.to_string(), "--bind_ip", "127.0.0.1", "--quiet"]).stdout(o).stderr(e);
    let mut con = chay(&mut m, "MongoDB")?;
    let kq = cho_cong(CONG_MONGO, &mut con, "MongoDB", Duration::from_secs(60));
    dang.con.push(("MongoDB", con));
    kq?;
    let mongo_url = format!("mongodb://127.0.0.1:{CONG_MONGO}/{TEN_CSDL}");

    // Dịch vụ AI (OCR)
    let (o, e) = nhat_ky(td, "ai")?;
    let mut a = lenh(app.join("python/python.exe"), &app.join("ai"));
    a.args(["-m", "uvicorn", "main:app", "--host", "127.0.0.1", "--port", &CONG_AI.to_string()])
        .env("MONGO_URI", &mongo_url)
        .env("MONGO_DB", TEN_CSDL)
        .env("AI_SERVICE_API_KEY", &cd.ai_key)
        .env("PYTHONUNBUFFERED", "1")
        .stdout(o)
        .stderr(e);
    let mut con = chay(&mut a, "dịch vụ AI")?;
    let kq = cho_cong(CONG_AI, &mut con, "Dịch vụ AI", Duration::from_secs(90));
    dang.con.push(("Dịch vụ AI", con));
    kq?;

    // Backend + giao diện web
    let (o, e) = nhat_ky(td, "backend")?;
    let mut b = lenh(app.join("node/node.exe"), &app.join("be"));
    b.arg("src/index.js")
        .env("NODE_ENV", "production")
        .env("PORT", cong.to_string())
        .env("MONGODB_URL", &mongo_url)
        .env("JWT_SECRET", &cd.jwt_secret)
        .env("AI_SERVICE_URL", format!("http://127.0.0.1:{CONG_AI}"))
        .env("AI_SERVICE_API_KEY", &cd.ai_key)
        .env("PYTHON_OCR_API_URL", format!("http://127.0.0.1:{CONG_AI}/api/ocr/run"))
        .env("BACKEND_PUBLIC_URL", format!("http://127.0.0.1:{cong}"))
        .env("FE_DIST_DIR", app.join("fe"))
        .env("UPLOADS_DIR", td.uploads())
        .env("PROMPT_CONFIG_PATH", app.join("config.setting.json"))
        .env("INIT_ADMIN_USERNAME", &cd.admin_ten)
        .env("INIT_ADMIN_PASSWORD", &cd.admin_mat_khau)
        .env("SHEET_STORAGE_DIR", td.sheet())
        .env("LAN_DISCOVERY_PORT", CONG_DO.to_string())
        .env("SERVER_DISPLAY_NAME", ten_may())
        .stdout(o)
        .stderr(e);
    let mut con = chay(&mut b, "backend")?;
    let kq = cho_cong(cong, &mut con, "Backend", Duration::from_secs(90));
    dang.con.push(("Backend", con));
    kq?;
    Ok(dang)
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

// ── Job Object: tiến trình con chết theo dema4 ─────────────────────────────────

/// Gọi Win32 (Job Object) — chỗ duy nhất trong Nhaplieu.com cần `unsafe`.
#[cfg(windows)]
#[allow(unsafe_code)]
fn gan_vao_job(con: &Child) {
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    struct Job(HANDLE);
    // Handle job chỉ dùng để gắn tiến trình; giữ tới hết đời app (đóng lúc app thoát → hệ điều hành giết con)
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}
    static JOB: OnceLock<Option<Job>> = OnceLock::new();

    let job = JOB.get_or_init(|| unsafe {
        let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if h.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        (ok != 0).then_some(Job(h))
    });
    if let Some(j) = job {
        unsafe {
            AssignProcessToJobObject(j.0, con.as_raw_handle() as HANDLE);
        }
    }
}

#[cfg(not(windows))]
fn gan_vao_job(_con: &Child) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn thu_muc(ten: &str) -> ThuMuc {
        let d = std::env::temp_dir().join(format!("dema4_maychu_{ten}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        ThuMuc(d)
    }

    fn goi_gia(p: &Path, thieu: Option<&str>) {
        let f = File::create(p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        for ten in FILE_BAT_BUOC {
            if Some(ten) == thieu {
                continue;
            }
            z.start_file(ten, o).unwrap();
            if ten == "phien-ban.json" {
                z.write_all(br#"{"phien_ban":"1.2.3"}"#).unwrap();
            } else {
                z.write_all(b"x").unwrap();
            }
        }
        z.start_file("../ngoai.txt", o).unwrap();
        z.write_all(b"khong duoc ra ngoai").unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn cai_goi_va_cap_nhat_giu_du_lieu() {
        let td = thu_muc("cai");
        fs::create_dir_all(&td.0).unwrap();
        let z = td.0.join("goi.zip");
        goi_gia(&z, None);
        assert_eq!(phien_ban_da_cai(&td), None);
        assert_eq!(cai_tu_zip(&td, &z, &|_, _| {}).unwrap(), "1.2.3");
        assert!(!td.0.join("ngoai.txt").exists(), "mục ../ không được thoát khỏi thư mục cài");
        // Dữ liệu nằm ngoài app/ → cập nhật không đụng tới
        fs::create_dir_all(td.sheet()).unwrap();
        fs::write(td.sheet().join("a.xlsx"), b"du lieu").unwrap();
        assert_eq!(cai_tu_zip(&td, &z, &|_, _| {}).unwrap(), "1.2.3");
        assert!(td.sheet().join("a.xlsx").exists());
        assert!(!td.0.join("app.moi").exists() && !td.0.join("app.cu").exists());
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn goi_thieu_file_thi_tu_choi_va_giu_ban_cu() {
        let td = thu_muc("thieu");
        fs::create_dir_all(&td.0).unwrap();
        let tot = td.0.join("tot.zip");
        let hong = td.0.join("hong.zip");
        goi_gia(&tot, None);
        goi_gia(&hong, Some("be/src/index.js"));
        cai_tu_zip(&td, &tot, &|_, _| {}).unwrap();
        let loi = cai_tu_zip(&td, &hong, &|_, _| {}).unwrap_err();
        assert!(loi.contains("be/src/index.js"), "{loi}");
        assert_eq!(phien_ban_da_cai(&td).as_deref(), Some("1.2.3"), "bản cũ vẫn còn");
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn cau_hinh_sinh_mot_lan() {
        let td = thu_muc("cd");
        let a = CauHinhMayChu::doc_hoac_tao(&td);
        assert_eq!(a.jwt_secret.len(), 64);
        assert_eq!(a.cong(), CONG_WEB_MAC_DINH);
        let b = CauHinhMayChu::doc_hoac_tao(&td);
        assert_eq!(a, b, "đọc lại không sinh khoá mới");
        let _ = fs::remove_dir_all(&td.0);
    }

    #[test]
    fn nguon_goi_mac_dinh_tren_dema4() {
        let mut cd = CauHinhMayChu::default();
        assert_eq!(cd.nguon(), NGUON_GOI_MAC_DINH);
        assert!(NGUON_GOI_MAC_DINH.ends_with(TEN_GOI));
        cd.dat_nguon(" http://192.168.1.5/goi.zip ");
        assert_eq!(cd.nguon(), "http://192.168.1.5/goi.zip");
        cd.dat_nguon(NGUON_GOI_MAC_DINH);
        assert!(cd.nguon_goi.is_empty(), "trùng mặc định thì lưu rỗng");
        cd.dat_nguon("");
        assert_eq!(cd.nguon(), NGUON_GOI_MAC_DINH);
    }

    #[test]
    fn mat_khau_co_chu_va_so() {
        for _ in 0..50 {
            let m = mat_khau_moi();
            assert_eq!(m.len(), 12);
            assert!(m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(|c| c.is_ascii_alphabetic()));
        }
    }

    #[test]
    fn chua_cai_thi_khong_khoi_dong() {
        let td = thu_muc("chua");
        let loi = khoi_dong(&td, &CauHinhMayChu::default()).err().unwrap();
        assert!(loi.contains("chưa cài"));
    }

    /// Đầu cuối với gói thật: tải từ `NGUON_GOI_MAC_DINH` (hoặc file trong biến `NHAPLIEU_GOI`) → cài → bật
    /// MongoDB + AI + backend → health, giao diện, đăng nhập quản trị ban đầu, dò LAN → tắt. Chạy tay:
    /// `cargo test --release -- --ignored --nocapture may_chu_that_dau_cuoi`
    #[test]
    #[ignore = "cần mạng + chạy gói máy chủ thật (~270 MB)"]
    fn may_chu_that_dau_cuoi() {
        let td = ThuMuc(std::env::temp_dir().join("dema4_maychu_that"));
        let _ = fs::remove_dir_all(&td.0);
        let zip = match std::env::var_os("NHAPLIEU_GOI") {
            Some(p) => PathBuf::from(p),
            None => {
                let z = td.0.join("tai_ve").join(TEN_GOI);
                let t = Instant::now();
                tai_goi(NGUON_GOI_MAC_DINH, &z, &|_, _| {}).expect("tải gói");
                println!("tải gói xong sau {:?}", t.elapsed());
                z
            }
        };
        let t = Instant::now();
        let pb = cai_tu_zip(&td, &zip, &|_, _| {}).expect("cài gói");
        println!("cài phiên bản {pb} sau {:?}", t.elapsed());
        assert_eq!(phien_ban_da_cai(&td).as_deref(), Some(pb.as_str()));

        let mut cd = CauHinhMayChu::doc_hoac_tao(&td);
        cd.cong_web = 3077;
        cd.ghi(&td);
        let t = Instant::now();
        let mut dang = match khoi_dong(&td, &cd) {
            Ok(d) => d,
            Err(e) => {
                in_nhat_ky(&td);
                panic!("khởi động: {e}");
            }
        };
        println!("khởi động xong sau {:?}", t.elapsed());
        let goc = format!("http://127.0.0.1:{}", cd.cong());

        // Backend sẵn sàng (CSDL + AI) — chờ tối đa 60 giây
        let t = Instant::now();
        let mut kq = super::super::may_chu::kiem_tra(&goc);
        while kq.is_err() && t.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_secs(2));
            kq = super::super::may_chu::kiem_tra(&goc);
        }
        if let Err(e) = &kq {
            in_nhat_ky(&td);
            panic!("health: {e}");
        }
        println!("health OK");

        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        // Giao diện web do backend phục vụ, kể cả đường dẫn SPA
        for p in ["/", "/admin/project"] {
            let mut r = agent.get(format!("{goc}{p}")).call().expect("GET giao diện");
            let html = r.body_mut().read_to_string().unwrap_or_default();
            assert_eq!(r.status().as_u16(), 200, "{p}");
            assert!(html.contains("<app-root") || html.contains("<base"), "{p} không phải trang Angular");
        }
        println!("giao diện OK");

        // Tài khoản quản trị ban đầu đăng nhập được
        let mut r = agent
            .post(format!("{goc}/api/auth/login"))
            .header("Content-Type", "application/json")
            .send(serde_json::json!({ "username": cd.admin_ten, "password": cd.admin_mat_khau }).to_string())
            .expect("POST đăng nhập");
        let s = r.status().as_u16();
        let body = r.body_mut().read_to_string().unwrap_or_default();
        if s != 200 {
            in_nhat_ky(&td);
        }
        assert_eq!(s, 200, "đăng nhập: {}", body.chars().take(300).collect::<String>());
        assert!(body.contains("access") || body.contains("token"), "không thấy token");
        println!("đăng nhập quản trị OK");

        // Máy khác dò thấy máy chủ trong LAN
        let ds = super::super::do_tim::do_tim(Duration::from_millis(1500));
        println!("dò LAN: {ds:?}");
        assert_eq!(ds.iter().filter(|m| m.cong == cd.cong()).count(), 1, "phải dò thấy đúng một máy chủ");

        assert!(dang.tien_trinh_da_thoat().is_none());
        dang.dung();
        std::thread::sleep(Duration::from_millis(500));
        assert!(cong_trong(&format!("127.0.0.1:{}", cd.cong())), "cổng web chưa được trả sau khi tắt");
        assert!(cong_trong(&format!("127.0.0.1:{CONG_MONGO}")), "MongoDB chưa tắt");
        println!("tắt OK");
    }

    fn in_nhat_ky(td: &ThuMuc) {
        for f in ["mongod", "ai", "backend"] {
            let s = fs::read_to_string(td.nhat_ky().join(format!("{f}.log"))).unwrap_or_default();
            let duoi: String = s.lines().rev().take(25).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
            println!("── {f}.log ──\n{duoi}");
        }
    }
}
