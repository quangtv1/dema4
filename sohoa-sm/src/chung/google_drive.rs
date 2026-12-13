//! Duyệt thư mục Google Drive bằng token tài khoản Google (Drive API v3): danh sách Drive (My Drive + Drive dùng chung),
//! thư mục con, tạo thư mục. Dùng cho hộp chọn thư mục Drive (Huỷ / Lưu) nơi app tạo Google Sheet kết quả.

use std::time::Duration;

use serde_json::{json, Value};

const GOC: &str = "https://www.googleapis.com/drive/v3";
pub const MIME_THU_MUC: &str = "application/vnd.google-apps.folder";
pub const MIME_SHEET: &str = "application/vnd.google-apps.spreadsheet";

/// Một thư mục / Drive: `id` dùng gọi API, `ten` để hiện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MucDrive {
    pub id: String,
    pub ten: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false).build().into()
}

/// Mã hoá tham số URL.
fn ma(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn doc(kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut ph = kq.map_err(|e| format!("Không kết nối được Google Drive: {e}"))?;
    let so = ph.status().as_u16();
    let v: Value = serde_json::from_str(&ph.body_mut().read_to_string().unwrap_or_default()).unwrap_or(Value::Null);
    if (200..300).contains(&so) {
        return Ok(v);
    }
    let tb = v["error"]["message"].as_str().unwrap_or("không rõ");
    Err(match so {
        401 => format!("Phiên Google hết hạn — đăng nhập lại ({tb})"),
        403 if tb.contains("has not been used") || tb.contains("disabled") => format!("Dự án Google Cloud chưa bật Google Drive API ({tb})"),
        403 | 404 => format!("Không có quyền mở thư mục này ({tb})"),
        _ => format!("Google Drive báo lỗi {so}: {tb}"),
    })
}

/// Lấy đủ các trang của 1 danh sách (`khoa` = "drives" / "files").
fn tat_ca(tk: &str, url: &str, khoa: &str) -> Result<Vec<MucDrive>, String> {
    let mut ds = Vec::new();
    let mut trang = String::new();
    loop {
        let u = if trang.is_empty() { url.to_string() } else { format!("{url}&pageToken={}", ma(&trang)) };
        let v = doc(agent().get(&u).header("Authorization", &format!("Bearer {tk}")).call())?;
        ds.extend(v[khoa].as_array().into_iter().flatten().filter_map(|m| Some(MucDrive { id: m["id"].as_str()?.to_string(), ten: m["name"].as_str().unwrap_or_default().to_string() })));
        match v["nextPageToken"].as_str() {
            Some(t) if !t.is_empty() && ds.len() < 5000 => trang = t.to_string(),
            _ => return Ok(ds),
        }
    }
}

/// My Drive (id `root`) + các Drive dùng chung tài khoản là thành viên.
pub fn ds_drive(tk: &str) -> Result<Vec<MucDrive>, String> {
    ds_drive_tai(GOC, tk)
}

fn ds_drive_tai(goc: &str, tk: &str) -> Result<Vec<MucDrive>, String> {
    // ID thật của My Drive (bí danh `root` quá ngắn để làm link thư mục)
    let goc_my = doc(agent().get(&format!("{goc}/files/root?fields=id")).header("Authorization", &format!("Bearer {tk}")).call())?;
    let mut ds = vec![MucDrive { id: goc_my["id"].as_str().unwrap_or("root").to_string(), ten: "My Drive".into() }];
    let mut chung = tat_ca(tk, &format!("{goc}/drives?pageSize=100&fields={}", ma("nextPageToken,drives(id,name)")), "drives")?;
    chung.sort_by_key(|d| d.ten.to_lowercase());
    ds.extend(chung);
    Ok(ds)
}

/// Thư mục con trực tiếp của `cha` (id thư mục / Drive dùng chung / `root`), xếp theo tên.
pub fn ds_thu_muc(tk: &str, cha: &str) -> Result<Vec<MucDrive>, String> {
    ds_thu_muc_tai(GOC, tk, cha)
}

fn ds_thu_muc_tai(goc: &str, tk: &str, cha: &str) -> Result<Vec<MucDrive>, String> {
    ds_theo_mime(goc, tk, cha, MIME_THU_MUC)
}

/// Google Sheet nằm trực tiếp trong `cha`, xếp theo tên.
pub fn ds_sheet(tk: &str, cha: &str) -> Result<Vec<MucDrive>, String> {
    ds_theo_mime(GOC, tk, cha, MIME_SHEET)
}

fn ds_theo_mime(goc: &str, tk: &str, cha: &str, mime: &str) -> Result<Vec<MucDrive>, String> {
    let q = format!("'{}' in parents and mimeType = '{mime}' and trashed = false", cha.replace('\'', ""));
    let url = format!(
        "{goc}/files?supportsAllDrives=true&includeItemsFromAllDrives=true&corpora=allDrives&pageSize=1000&orderBy=name_natural&fields={}&q={}",
        ma("nextPageToken,files(id,name)"),
        ma(&q)
    );
    tat_ca(tk, &url, "files")
}

/// Tạo thư mục `ten` trong `cha`; trả thư mục mới.
pub fn tao_thu_muc(tk: &str, cha: &str, ten: &str) -> Result<MucDrive, String> {
    tao_thu_muc_tai(GOC, tk, cha, ten)
}

fn tao_thu_muc_tai(goc: &str, tk: &str, cha: &str, ten: &str) -> Result<MucDrive, String> {
    let ten = ten.trim();
    if ten.is_empty() {
        return Err("Nhập tên thư mục".into());
    }
    let than = json!({ "name": ten, "mimeType": MIME_THU_MUC, "parents": [cha] });
    let v = doc(agent()
        .post(&format!("{goc}/files?supportsAllDrives=true&fields=id,name"))
        .header("Authorization", &format!("Bearer {tk}"))
        .header("Content-Type", "application/json")
        .send(than.to_string()))?;
    Ok(MucDrive { id: v["id"].as_str().ok_or("Google Drive không trả ID thư mục")?.to_string(), ten: v["name"].as_str().unwrap_or(ten).to_string() })
}

/// Đủ chuỗi thư mục từ gốc tới `id`: `["My Drive", "A", "B"]` hoặc `[<tên Drive dùng chung>, "A", "B"]` — đi ngược
/// theo thư mục cha. Dùng để hiện đường dẫn đầy đủ của thư mục đã lưu khi cấu hình chỉ nhớ tên thư mục cuối.
pub fn duong_thu_muc(tk: &str, id: &str) -> Result<Vec<String>, String> {
    duong_thu_muc_tai(GOC, tk, id)
}

fn duong_thu_muc_tai(goc: &str, tk: &str, id: &str) -> Result<Vec<String>, String> {
    let lay = |u: String| doc(agent().get(&u).header("Authorization", &format!("Bearer {tk}")).call());
    let mut ten = Vec::new();
    let mut cur = id.to_string();
    let mut drive_id: Option<String> = None;
    for _ in 0..64 {
        // Gốc Drive dùng chung: tên lấy từ danh sách Drive (files.get trên id Drive không trả tên Drive)
        if drive_id.as_deref() == Some(cur.as_str()) {
            let v = lay(format!("{goc}/drives/{}?fields=name", ma(&cur)))?;
            ten.push(v["name"].as_str().unwrap_or("Drive dùng chung").to_string());
            break;
        }
        let v = lay(format!("{goc}/files/{}?supportsAllDrives=true&fields={}", ma(&cur), ma("id,name,parents,driveId")))?;
        if drive_id.is_none() {
            drive_id = v["driveId"].as_str().map(str::to_string);
        }
        match v["parents"].as_array().and_then(|p| p.first()).and_then(|p| p.as_str()) {
            Some(cha) => {
                ten.push(v["name"].as_str().unwrap_or_default().to_string());
                cur = cha.to_string();
            }
            // Hết cha: gốc My Drive (hoặc thư mục được chia sẻ không xem được cha — giữ tên của nó làm gốc)
            None => {
                let goc_ten = if drive_id.is_none() && v["name"].as_str() == Some("My Drive") { "My Drive" } else { v["name"].as_str().unwrap_or_default() };
                ten.push(goc_ten.to_string());
                break;
            }
        }
    }
    ten.reverse();
    Ok(ten)
}

/// Link mở thư mục trên trình duyệt (cũng là dạng `sheet::id_thu_muc` đọc được).
pub fn link_thu_muc(id: &str) -> String {
    format!("https://drive.google.com/drive/folders/{id}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// Máy chủ Drive giả: trả lần lượt các câu trả lời `tl`, ghi lại dòng yêu cầu.
    fn may_gia(tl: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let nghe = TcpListener::bind("127.0.0.1:0").unwrap();
        let goc = format!("http://{}", nghe.local_addr().unwrap());
        let nk = Arc::new(Mutex::new(Vec::new()));
        let n2 = nk.clone();
        std::thread::spawn(move || {
            for ((ma, json), s) in tl.into_iter().zip(nghe.incoming().flatten()) {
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
                n2.lock().unwrap().push(format!("{} {}", dau.trim(), String::from_utf8_lossy(&than)));
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 {ma} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len());
            }
        });
        (goc, nk)
    }

    #[test]
    fn ds_drive_co_my_drive_va_drive_dung_chung_qua_nhieu_trang() {
        let (goc, nk) = may_gia(vec![(200, r#"{"id":"0AMyDriveGoc123"}"#), (200, r#"{"drives":[{"id":"d2","name":"Phòng B"}],"nextPageToken":"t2"}"#), (200, r#"{"drives":[{"id":"d1","name":"an ninh"}]}"#)]);
        let ds = ds_drive_tai(&goc, "tk").unwrap();
        assert_eq!(ds.iter().map(|d| d.ten.as_str()).collect::<Vec<_>>(), ["My Drive", "an ninh", "Phòng B"]);
        assert_eq!(ds[0].id, "0AMyDriveGoc123");
        assert!(nk.lock().unwrap()[2].contains("pageToken=t2"));
    }

    #[test]
    fn ds_thu_muc_loc_thu_muc_con_va_bao_loi_quyen() {
        let (goc, nk) = may_gia(vec![(200, r#"{"files":[{"id":"f1","name":"2026"}]}"#), (403, r#"{"error":{"message":"The user does not have sufficient permissions"}}"#)]);
        assert_eq!(ds_thu_muc_tai(&goc, "tk", "root").unwrap(), vec![MucDrive { id: "f1".into(), ten: "2026".into() }]);
        let dong = nk.lock().unwrap()[0].clone();
        assert!(dong.contains("supportsAllDrives=true") && dong.contains("%27root%27+in+parents"), "{dong}");
        assert!(ds_thu_muc_tai(&goc, "tk", "x").unwrap_err().contains("Không có quyền"));
    }

    #[test]
    fn tao_thu_muc_gui_cha_va_ten() {
        let (goc, nk) = may_gia(vec![(200, r#"{"id":"moi","name":"Kết quả"}"#)]);
        assert_eq!(tao_thu_muc_tai(&goc, "tk", "cha1", " Kết quả ").unwrap().id, "moi");
        let d = nk.lock().unwrap()[0].clone();
        assert!(d.starts_with("POST") && d.contains(r#""parents":["cha1"]"#) && d.contains(MIME_THU_MUC));
        assert!(tao_thu_muc_tai(&goc, "tk", "cha1", "  ").is_err());
    }
}
