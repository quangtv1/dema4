//! Đăng nhập Google qua trình duyệt (OAuth 2.0 cho ứng dụng máy tính: loopback `127.0.0.1` + PKCE), làm mới và thu hồi
//! phiên. App mở trang đăng nhập Google trên trình duyệt mặc định, nghe 1 lần gọi lại ở cổng ngẫu nhiên trên máy, đổi
//! mã lấy refresh token (giữ trong kho bí mật mã hoá) + email. Access token chỉ nằm trong bộ nhớ, tự làm mới gần hạn.
//! Client ID / secret (loại Desktop app — Google coi secret này không bí mật) lấy từ trạm license, không nằm trong mã.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::Value;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Quyền xin: email (hiện tài khoản) + Drive (duyệt thư mục, tạo / ghi Google Sheet).
pub const PHAM_VI: &str = "openid email https://www.googleapis.com/auth/drive";
/// Chờ người dùng đăng nhập trên trình duyệt tối đa.
const CHO_DANG_NHAP: Duration = Duration::from_secs(300);

/// Mã ứng dụng OAuth (Desktop app) của dự án Google Cloud.
#[derive(Clone)]
pub struct CauHinhOAuth {
    pub client_id: String,
    pub client_secret: Zeroizing<String>,
}

impl std::fmt::Debug for CauHinhOAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CauHinhOAuth").field("client_id", &self.client_id).finish_non_exhaustive()
    }
}

/// Địa chỉ dịch vụ Google (test thay bằng máy chủ giả).
#[derive(Debug, Clone)]
pub struct DiaChiGoogle {
    pub dang_nhap: String,
    pub token: String,
    pub thu_hoi: String,
    pub nguoi_dung: String,
}

impl Default for DiaChiGoogle {
    fn default() -> Self {
        Self {
            dang_nhap: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            thu_hoi: "https://oauth2.googleapis.com/revoke".into(),
            nguoi_dung: "https://openidconnect.googleapis.com/v1/userinfo".into(),
        }
    }
}

/// Phiên đăng nhập lưu lâu dài: email + refresh token.
#[derive(Clone)]
pub struct PhienGoogle {
    pub email: String,
    pub refresh: Zeroizing<String>,
}

impl std::fmt::Debug for PhienGoogle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhienGoogle").field("email", &self.email).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoiGoogle {
    /// Phiên hết hạn / bị thu hồi (`invalid_grant`): phải đăng nhập lại.
    HetPhien,
    /// Người dùng bấm Huỷ trong app hoặc từ chối trên trang Google.
    DaHuy,
    /// Quá thời gian chờ đăng nhập.
    QuaGio,
    Mang(String),
    /// Google trả lỗi khác.
    May(String),
}

impl std::fmt::Display for LoiGoogle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoiGoogle::HetPhien => write!(f, "Phiên Google hết hạn — đăng nhập lại"),
            LoiGoogle::DaHuy => write!(f, "Đã huỷ đăng nhập Google"),
            LoiGoogle::QuaGio => write!(f, "Quá 5 phút chưa đăng nhập xong trên trình duyệt — thử lại"),
            LoiGoogle::Mang(e) => write!(f, "Không kết nối được Google: {e}"),
            LoiGoogle::May(e) => write!(f, "Google báo lỗi: {e}"),
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false).build().into()
}

fn b64url(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// Chuỗi ngẫu nhiên an toàn (base64url của `n` byte).
fn ngau_nhien(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::getrandom(&mut b).expect("nguồn ngẫu nhiên của hệ điều hành");
    b64url(&b)
}

/// PKCE: (verifier, challenge S256).
fn pkce() -> (Zeroizing<String>, String) {
    let v = ngau_nhien(48);
    let c = b64url(&Sha256::digest(v.as_bytes()));
    (Zeroizing::new(v), c)
}

/// Câu trả lời JSON của Google; lỗi `invalid_grant` → `HetPhien`.
fn doc_tra_loi(kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, LoiGoogle> {
    let mut ph = kq.map_err(|e| LoiGoogle::Mang(e.to_string()))?;
    let ma = ph.status().as_u16();
    let than = ph.body_mut().read_to_string().map_err(|e| LoiGoogle::Mang(e.to_string()))?;
    let v: Value = serde_json::from_str(&than).unwrap_or(Value::Null);
    if (200..300).contains(&ma) {
        return Ok(v);
    }
    if v["error"] == "invalid_grant" {
        return Err(LoiGoogle::HetPhien);
    }
    let mo_ta = v["error_description"].as_str().or(v["error"].as_str()).map_or_else(|| format!("HTTP {ma}"), str::to_string);
    Err(LoiGoogle::May(mo_ta))
}

/// Mở `url` bằng trình duyệt mặc định.
pub fn mo_trinh_duyet(url: &str) -> Result<(), String> {
    let mut lenh = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else {
        let mut c = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        c.arg(url);
        c
    };
    lenh.spawn().map(|_| ()).map_err(|e| format!("Không mở được trình duyệt: {e}"))
}

/// Trang trả về trình duyệt sau khi đăng nhập.
fn trang_ket_qua(ok: bool) -> String {
    let (tieu, chu) = if ok { ("Đã đăng nhập", "Đã đăng nhập Google. Quay lại ứng dụng Sổ hoá SM — có thể đóng tab này.") } else { ("Chưa đăng nhập", "Chưa đăng nhập được Google. Quay lại ứng dụng Sổ hoá SM để thử lại.") };
    let than = format!("<!doctype html><meta charset=utf-8><title>{tieu}</title><body style=\"font-family:system-ui;text-align:center;padding-top:15vh\"><h2>{tieu}</h2><p>{chu}</p></body>");
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{than}", than.len())
}

/// Chờ trình duyệt gọi lại `http://127.0.0.1:<cổng>/?code=…&state=…`; trả `code`. Bỏ qua yêu cầu lạc (favicon…).
fn cho_goi_lai(nghe: &TcpListener, state: &str, huy: &AtomicBool, cho: Duration) -> Result<Zeroizing<String>, LoiGoogle> {
    nghe.set_nonblocking(true).map_err(|e| LoiGoogle::Mang(e.to_string()))?;
    let het = Instant::now() + cho;
    loop {
        if huy.load(Ordering::Relaxed) {
            return Err(LoiGoogle::DaHuy);
        }
        if Instant::now() > het {
            return Err(LoiGoogle::QuaGio);
        }
        let (mut s, _) = match nghe.accept() {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            Err(e) => return Err(LoiGoogle::Mang(e.to_string())),
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut dong = String::new();
        if BufReader::new(&s).read_line(&mut dong).is_err() {
            continue;
        }
        // "GET /?code=…&state=… HTTP/1.1"
        let duong = dong.split_whitespace().nth(1).unwrap_or("");
        let Ok(u) = url::Url::parse(&format!("http://127.0.0.1{duong}")) else { continue };
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        if !q.contains_key("code") && !q.contains_key("error") {
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let dung_state = q.get("state").map(String::as_str) == Some(state);
        let code = q.get("code").filter(|_| dung_state).cloned();
        let _ = s.write_all(trang_ket_qua(code.is_some()).as_bytes());
        return match (code, q.get("error")) {
            (Some(c), _) => Ok(Zeroizing::new(c)),
            (None, Some(e)) if e == "access_denied" => Err(LoiGoogle::DaHuy),
            (None, Some(e)) => Err(LoiGoogle::May(e.clone())),
            (None, None) => Err(LoiGoogle::May("Trả lời đăng nhập không khớp phiên (state) — thử lại".into())),
        };
    }
}

/// Đăng nhập: mở trang Google (qua `mo`, thật là `mo_trinh_duyet`), chờ gọi lại, đổi mã → phiên + email.
pub fn dang_nhap(ch: &CauHinhOAuth, dc: &DiaChiGoogle, mo: impl Fn(&str) -> Result<(), String>, huy: &AtomicBool) -> Result<PhienGoogle, LoiGoogle> {
    dang_nhap_cho(ch, dc, mo, huy, CHO_DANG_NHAP)
}

fn dang_nhap_cho(ch: &CauHinhOAuth, dc: &DiaChiGoogle, mo: impl Fn(&str) -> Result<(), String>, huy: &AtomicBool, cho: Duration) -> Result<PhienGoogle, LoiGoogle> {
    let nghe = TcpListener::bind("127.0.0.1:0").map_err(|e| LoiGoogle::Mang(format!("không mở được cổng trên máy: {e}")))?;
    let cong = nghe.local_addr().map_err(|e| LoiGoogle::Mang(e.to_string()))?.port();
    let chuyen_ve = format!("http://127.0.0.1:{cong}");
    let (verifier, challenge) = pkce();
    let state = ngau_nhien(16);
    let mut u = url::Url::parse(&dc.dang_nhap).map_err(|e| LoiGoogle::May(e.to_string()))?;
    u.query_pairs_mut()
        .append_pair("client_id", &ch.client_id)
        .append_pair("redirect_uri", &chuyen_ve)
        .append_pair("response_type", "code")
        .append_pair("scope", PHAM_VI)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent select_account");
    mo(u.as_str()).map_err(LoiGoogle::Mang)?;
    let code = cho_goi_lai(&nghe, &state, huy, cho)?;
    let v = doc_tra_loi(agent().post(&dc.token).send_form([
        ("code", code.as_str()),
        ("client_id", ch.client_id.as_str()),
        ("client_secret", ch.client_secret.as_str()),
        ("redirect_uri", chuyen_ve.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ]))?;
    let refresh = v["refresh_token"].as_str().ok_or_else(|| LoiGoogle::May("Google không trả refresh token".into()))?;
    let access = v["access_token"].as_str().unwrap_or_default();
    let nd = doc_tra_loi(agent().get(&dc.nguoi_dung).header("Authorization", &format!("Bearer {access}")).call())?;
    let email = nd["email"].as_str().unwrap_or_default().to_string();
    nho_token(refresh, access, v["expires_in"].as_u64().unwrap_or(3600));
    Ok(PhienGoogle { email, refresh: Zeroizing::new(refresh.to_string()) })
}

/// Access token đang nhớ theo băm refresh token: (token, hết hạn lúc).
static NHO: Mutex<Option<HashMap<String, (Zeroizing<String>, Instant)>>> = Mutex::new(None);

fn khoa_nho(refresh: &str) -> String {
    b64url(&Sha256::digest(refresh.as_bytes())[..12])
}

fn nho_token(refresh: &str, access: &str, giay: u64) {
    if access.is_empty() {
        return;
    }
    // Làm mới sớm 5 phút trước hạn
    let het = Instant::now() + Duration::from_secs(giay.saturating_sub(300).max(60));
    NHO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(khoa_nho(refresh), (Zeroizing::new(access.to_string()), het));
}

/// Access token dùng được của phiên (nhớ trong bộ nhớ, gần hạn thì làm mới).
pub fn token(ch: &CauHinhOAuth, dc: &DiaChiGoogle, phien: &PhienGoogle) -> Result<Zeroizing<String>, LoiGoogle> {
    let k = khoa_nho(&phien.refresh);
    if let Some((t, het)) = NHO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&k)) {
        if Instant::now() < *het {
            return Ok(t.clone());
        }
    }
    let v = doc_tra_loi(agent().post(&dc.token).send_form([
        ("client_id", ch.client_id.as_str()),
        ("client_secret", ch.client_secret.as_str()),
        ("refresh_token", phien.refresh.as_str()),
        ("grant_type", "refresh_token"),
    ]))?;
    let access = v["access_token"].as_str().ok_or_else(|| LoiGoogle::May("Google không trả access token".into()))?;
    nho_token(&phien.refresh, access, v["expires_in"].as_u64().unwrap_or(3600));
    Ok(Zeroizing::new(access.to_string()))
}

/// Đăng xuất: thu hồi phiên ở Google (lỗi mạng bỏ qua — vẫn xoá trên máy) và quên access token.
pub fn dang_xuat(dc: &DiaChiGoogle, phien: &PhienGoogle) {
    if let Some(m) = NHO.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.remove(&khoa_nho(&phien.refresh));
    }
    let _ = agent().post(&dc.thu_hoi).send_form([("token", phien.refresh.as_str())]);
}

// ----- Phiên lưu trên máy (kho bí mật mã hoá) -----

fn khoa_kho(email: &str) -> String {
    format!("google_oauth:{}", email.trim().to_lowercase())
}

/// Phiên đã lưu của tài khoản `email` (refresh token nằm trong kho bí mật của máy).
pub fn phien_da_luu(email: &str) -> Option<PhienGoogle> {
    if email.trim().is_empty() {
        return None;
    }
    let r = crate::chung::luu_tru_s3::bi_mat::kho_he_thong().doc(&khoa_kho(email))?;
    Some(PhienGoogle { email: email.trim().to_string(), refresh: r })
}

pub fn luu_phien(p: &PhienGoogle) -> Result<(), String> {
    crate::chung::luu_tru_s3::bi_mat::kho_he_thong().luu(&khoa_kho(&p.email), &p.refresh)
}

/// Đăng xuất tài khoản `email`: thu hồi ở Google + xoá khỏi máy.
pub fn dang_xuat_email(email: &str) {
    if let Some(p) = phien_da_luu(email) {
        dang_xuat(&DiaChiGoogle::default(), &p);
    }
    let _ = crate::chung::luu_tru_s3::bi_mat::kho_he_thong().xoa(&khoa_kho(email));
}

/// Đăng nhập thật: client từ trạm, mở trình duyệt mặc định, lưu phiên vào máy.
pub fn dang_nhap_luu(huy: &AtomicBool) -> Result<PhienGoogle, String> {
    let ch = crate::chung::tram::cau_hinh_oauth()?;
    let p = dang_nhap(&ch, &DiaChiGoogle::default(), mo_trinh_duyet, huy).map_err(|e| e.to_string())?;
    if p.email.is_empty() {
        return Err("Google không trả email tài khoản".into());
    }
    luu_phien(&p)?;
    Ok(p)
}

/// Access token của tài khoản `email` đã đăng nhập trên máy này (dùng cho Drive / Sheets).
pub fn token_email(email: &str) -> Result<String, String> {
    let p = phien_da_luu(email).ok_or_else(|| format!("Chưa đăng nhập Google {email} trên máy này — Cấu hình › Kho đám mây › Tài khoản Google › Đăng nhập"))?;
    let ch = crate::chung::tram::cau_hinh_oauth()?;
    token(&ch, &DiaChiGoogle::default(), &p).map(|t| t.to_string()).map_err(|e| match e {
        LoiGoogle::HetPhien => format!("Phiên Google của {email} hết hạn — Cấu hình › Kho đám mây › Tài khoản Google › Đăng nhập lại"),
        e => e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::sync::Arc;

    /// Máy chủ Google giả: `/token`, `/userinfo`, `/revoke`; ghi lại thân các yêu cầu.
    fn may_gia(tra_token: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> (DiaChiGoogle, Arc<Mutex<Vec<String>>>) {
        let nghe = TcpListener::bind("127.0.0.1:0").unwrap();
        let goc = format!("http://{}", nghe.local_addr().unwrap());
        let nhat_ky = Arc::new(Mutex::new(Vec::new()));
        let nk = nhat_ky.clone();
        std::thread::spawn(move || {
            for s in nghe.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut dau = String::new();
                r.read_line(&mut dau).unwrap();
                let mut dai = 0;
                loop {
                    let mut d = String::new();
                    r.read_line(&mut d).unwrap();
                    if d == "\r\n" || d.is_empty() {
                        break;
                    }
                    if let Some(v) = d.to_ascii_lowercase().strip_prefix("content-length:") {
                        dai = v.trim().parse().unwrap();
                    }
                }
                let mut than = vec![0; dai];
                r.read_exact(&mut than).unwrap();
                let than = String::from_utf8(than).unwrap();
                nk.lock().unwrap().push(format!("{} {than}", dau.split_whitespace().nth(1).unwrap_or("")));
                let (ma, json) = if dau.contains("/token") {
                    tra_token(&than)
                } else if dau.contains("/userinfo") {
                    (200, r#"{"email":"nguoi.dung@example.com"}"#.into())
                } else {
                    (200, "{}".into())
                };
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 {ma} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len());
            }
        });
        let dc = DiaChiGoogle { dang_nhap: format!("{goc}/auth"), token: format!("{goc}/token"), thu_hoi: format!("{goc}/revoke"), nguoi_dung: format!("{goc}/userinfo") };
        (dc, nhat_ky)
    }

    fn ch() -> CauHinhOAuth {
        CauHinhOAuth { client_id: "id-thu".into(), client_secret: Zeroizing::new("bi-mat-thu".into()) }
    }

    /// "Trình duyệt" giả: đọc redirect_uri + state trong URL đăng nhập rồi gọi lại như Google (`sua` đổi query).
    fn trinh_duyet(sua: fn(&str, &str) -> String) -> impl Fn(&str) -> Result<(), String> {
        move |url: &str| {
            let u = url::Url::parse(url).unwrap();
            let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
            assert_eq!(q["code_challenge_method"], "S256");
            assert_eq!(q["scope"], PHAM_VI);
            let goi = format!("{}/?{}", q["redirect_uri"], sua("ma-dang-nhap", &q["state"]));
            std::thread::spawn(move || {
                let _ = ureq::get(&goi).call();
            });
            Ok(())
        }
    }

    #[test]
    fn dang_nhap_doi_ma_lay_phien_va_email() {
        let (dc, nk) = may_gia(|than| {
            assert!(than.contains("grant_type=authorization_code") && than.contains("code=ma-dang-nhap") && than.contains("code_verifier="));
            (200, r#"{"access_token":"at1","refresh_token":"rt1","expires_in":3600}"#.into())
        });
        let p = dang_nhap_cho(&ch(), &dc, trinh_duyet(|c, s| format!("code={c}&state={s}")), &AtomicBool::new(false), Duration::from_secs(10)).unwrap();
        assert_eq!((p.email.as_str(), p.refresh.as_str()), ("nguoi.dung@example.com", "rt1"));
        assert_eq!(token(&ch(), &dc, &p).unwrap().as_str(), "at1", "access token vừa nhận được nhớ lại");
        assert_eq!(nk.lock().unwrap().iter().filter(|d| d.starts_with("/token")).count(), 1);
        assert!(!format!("{p:?}").contains("rt1"), "Debug không lộ refresh token");
    }

    #[test]
    fn sai_state_hoac_tu_choi_thi_khong_dang_nhap() {
        let (dc, _) = may_gia(|_| (200, r#"{"access_token":"a","refresh_token":"r"}"#.into()));
        let e = dang_nhap_cho(&ch(), &dc, trinh_duyet(|c, _| format!("code={c}&state=khac")), &AtomicBool::new(false), Duration::from_secs(10)).unwrap_err();
        assert!(matches!(e, LoiGoogle::May(m) if m.contains("state")));
        let e = dang_nhap_cho(&ch(), &dc, trinh_duyet(|_, s| format!("error=access_denied&state={s}")), &AtomicBool::new(false), Duration::from_secs(10)).unwrap_err();
        assert_eq!(e, LoiGoogle::DaHuy);
    }

    #[test]
    fn huy_hoac_qua_gio_khi_cho_trinh_duyet() {
        let (dc, _) = may_gia(|_| (200, "{}".into()));
        let e = dang_nhap_cho(&ch(), &dc, |_| Ok(()), &AtomicBool::new(true), Duration::from_secs(10)).unwrap_err();
        assert_eq!(e, LoiGoogle::DaHuy);
        let e = dang_nhap_cho(&ch(), &dc, |_| Ok(()), &AtomicBool::new(false), Duration::from_millis(300)).unwrap_err();
        assert_eq!(e, LoiGoogle::QuaGio);
    }

    #[test]
    fn lam_moi_token_va_het_phien() {
        let (dc, nk) = may_gia(|than| {
            if than.contains("refresh_token=rt-het") {
                (400, r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#.into())
            } else {
                (200, r#"{"access_token":"moi","expires_in":3600}"#.into())
            }
        });
        let p = PhienGoogle { email: "a@b".into(), refresh: Zeroizing::new("rt-con".into()) };
        assert_eq!(token(&ch(), &dc, &p).unwrap().as_str(), "moi");
        assert_eq!(token(&ch(), &dc, &p).unwrap().as_str(), "moi");
        assert_eq!(nk.lock().unwrap().len(), 1, "lần 2 dùng token đang nhớ");
        let het = PhienGoogle { email: "a@b".into(), refresh: Zeroizing::new("rt-het".into()) };
        assert_eq!(token(&ch(), &dc, &het).unwrap_err(), LoiGoogle::HetPhien);
        dang_xuat(&dc, &p);
        assert!(nk.lock().unwrap().iter().any(|d| d.starts_with("/revoke") && d.contains("token=rt-con")));
    }
}
