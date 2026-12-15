//! Gọi Gemini theo lô qua Vertex AI batch prediction: giá khoảng 50% gọi trực tiếp, Google xử lý trong vài phút tới
//! 24 giờ. Cần file khoá JSON service account (vai trò Vertex AI User + Storage Object Admin trên bucket) và 1 bucket
//! Cloud Storage — khoá express `AQ.…` không tạo được lệnh batch.
//!
//! Gửi: file trên kho → dòng JSONL trỏ thẳng `gs://…pdf` (không tải gì); file trên máy → PDF các trang cần đọc (hoặc
//! ảnh 1 trang) lên bucket theo băm nội dung (`sohoa-sm/anh/<băm>.pdf|.jpg`; đã có thì bỏ qua — chạy lại không tải
//! lại), mỗi file 1 dòng JSONL `{key, request}` (`key` = băm câu lệnh + dữ liệu, trỏ `gs://…`) → bucket → tạo job. File trên bucket giữ lại sau khi nhận (chạy lại dùng tiếp ảnh, xem lại kết quả).
//! Nhận: tải `predictions.jsonl` (Google giữ nguyên `key`) → [`TraSan`] trả lời đúng trang theo `key` → chạy hàng đợi
//! như gọi trực tiếp (gộp trang, chuẩn hoá, ghi kết quả, đếm token).
//! Khung vùng giá trị (`box_2d`): xin trong câu lệnh lô như gọi trực tiếp; cờ lưu trong [`Lo`] để lúc nhận dựng lại đúng
//! câu lệnh (khoá yêu cầu theo câu lệnh). Đối chiếu OCR: chạy lúc nhận, đúng các trang đã gửi, như gọi trực tiếp.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::anh::CauHinhAnh;
use super::chay::{chay_hang, SuKien};
use super::loai_tai_lieu::LoaiTaiLieu;
use super::mo_hinh::{noi_dung_vertex, DemToken, KetNoi, LoiDoc, MoHinhDoc};
use super::sheet::{ma_url, token_sa};

const PHAM_VI: &str = "https://www.googleapis.com/auth/cloud-platform";
const FILE_DS: &str = "lo_vertex.json";
const GCS: &str = "https://storage.googleapis.com";

/// Thông số lô (Cấu hình › Bóc tách › Gemini).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CauHinhLo {
    pub file_khoa: String,
    pub bucket: String,
    /// Vùng Vertex; trống = `global` (model Gemini mới nhất chỉ có ở đây).
    pub vung: String,
}

impl CauHinhLo {
    fn vung(&self) -> &str {
        Some(self.vung.trim()).filter(|v| !v.is_empty()).unwrap_or("global")
    }

    fn host(&self) -> String {
        match self.vung() {
            "global" => "aiplatform.googleapis.com".into(),
            v => format!("{v}-aiplatform.googleapis.com"),
        }
    }

    fn bucket(&self) -> &str {
        self.bucket.trim().trim_start_matches("gs://").trim_end_matches('/')
    }

    fn kiem(&self) -> Result<(), String> {
        if self.file_khoa.trim().is_empty() {
            return Err("Gửi theo lô cần mô hình Gemini xác thực bằng file JSON service account (Cấu hình › Kho đám mây)".into());
        }
        if self.bucket().is_empty() {
            return Err("Gửi theo lô chỉ nhận thư mục PDF trên bucket Google Cloud Storage".into());
        }
        Ok(())
    }
}

/// Một lô đã gửi, lưu trong thư mục dữ liệu ẩn của thư mục nguồn tới khi nhận xong.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lo {
    /// Tên job đầy đủ `projects/…/locations/…/batchPredictionJobs/…`.
    pub job: String,
    pub host: String,
    pub bucket: String,
    /// Thư mục của lô trong bucket (`sohoa-sm/lo-…/`): đầu vào + kết quả (giữ lại sau khi nhận).
    pub thu_muc: String,
    pub model: String,
    /// Tên loại tài liệu lúc gửi (câu lệnh theo loại → chỉ nhận khi đang chọn đúng loại này).
    pub loai: String,
    pub files: Vec<PathBuf>,
    pub so_yeu_cau: usize,
    /// Giờ gửi (hiển thị).
    pub gui_luc: String,
    /// Lúc gửi (unix ms) — tính thời gian chờ Google.
    #[serde(default)]
    pub gui_ms: u64,
    /// Trạng thái Vertex biết gần nhất (`JOB_STATE_…`).
    pub trang_thai: String,
    #[serde(default)]
    pub loi: Option<String>,
    /// Số ảnh trang phải tải mới lúc gửi (còn lại đã có sẵn trên bucket).
    #[serde(default)]
    pub anh_moi: usize,
    /// Đã báo trạm (Telegram) lô kết thúc trên Google.
    #[serde(default)]
    pub da_bao_xong: bool,
    /// Câu lệnh lô có xin khung vùng giá trị (`<biến>_box_2d`); lô gửi từ bản cũ = không.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub xin_khung: bool,
}

impl Lo {
    /// Google đã xử lý xong (có kết quả để nhận).
    pub fn xong(&self) -> bool {
        matches!(self.trang_thai.as_str(), "JOB_STATE_SUCCEEDED" | "JOB_STATE_PARTIALLY_SUCCEEDED")
    }

    /// Kết thúc mà không có kết quả.
    pub fn hong(&self) -> bool {
        matches!(self.trang_thai.as_str(), "JOB_STATE_FAILED" | "JOB_STATE_CANCELLED" | "JOB_STATE_EXPIRED")
    }

    pub fn mo_ta(&self) -> &'static str {
        match self.trang_thai.as_str() {
            "JOB_STATE_QUEUED" | "JOB_STATE_PENDING" => "đang xếp hàng trên Google",
            "JOB_STATE_RUNNING" => "Google đang xử lý",
            "JOB_STATE_SUCCEEDED" => "đã xong, đang nhận kết quả",
            "JOB_STATE_PARTIALLY_SUCCEEDED" => "xong một phần, đang nhận kết quả",
            "JOB_STATE_FAILED" => "Google báo lỗi",
            "JOB_STATE_CANCELLING" | "JOB_STATE_CANCELLED" => "đã huỷ",
            "JOB_STATE_EXPIRED" => "quá hạn 24 giờ",
            _ => "đang chờ Google",
        }
    }
}

fn file_ds(goc: &Path) -> PathBuf {
    crate::chung::du_lieu_an::thu_muc_an(goc).join(FILE_DS)
}

/// Các lô đã gửi của thư mục nguồn `goc`.
pub fn doc_ds(goc: &Path) -> Vec<Lo> {
    std::fs::read_to_string(file_ds(goc)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn ghi_ds(goc: &Path, ds: &[Lo]) {
    let f = file_ds(goc);
    if ds.is_empty() {
        let _ = std::fs::remove_file(f);
        return;
    }
    if let Some(cha) = f.parent() {
        let _ = std::fs::create_dir_all(cha);
    }
    let _ = std::fs::write(f, serde_json::to_string_pretty(ds).unwrap_or_default());
}

/// Khoá 1 yêu cầu: băm câu lệnh + ảnh trang (cùng trang, cùng cấu hình ảnh → cùng khoá).
pub fn khoa(cau_lenh: &str, jpeg: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(cau_lenh.as_bytes());
    h.update([0]);
    h.update(jpeg);
    h.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// Thư mục ảnh trang dùng chung mọi lô trong bucket (tên = băm nội dung ảnh).
const THU_MUC_ANH: &str = "sohoa-sm/anh/";

/// Tên file trên bucket: băm nội dung (cùng nội dung → cùng tên, tải 1 lần); `duoi` = `jpg` (ảnh trang) / `pdf`
/// (PDF các trang cần đọc của file trên máy).
fn ten_anh(du_lieu: &[u8], duoi: &str) -> String {
    let h = Sha256::digest(du_lieu);
    format!("{THU_MUC_ANH}{}.{duoi}", h[..16].iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// Nơi để ảnh trang của lô: tải lên bucket (bỏ qua ảnh đã có).
struct NoiAnh<'a> {
    token: &'a str,
    bucket: &'a str,
    /// Tên ảnh đã có trên bucket (liệt kê trước + ảnh vừa tải).
    da_co: Mutex<HashSet<String>>,
    /// Số ảnh đã tải mới lần này.
    tai_moi: std::sync::atomic::AtomicUsize,
}

impl NoiAnh<'_> {
    /// `gs://` của file (`mime` = image/jpeg | application/pdf), tải lên nếu bucket chưa có.
    fn dat(&self, du_lieu: &[u8], mime: &str) -> Result<String, String> {
        let ten = ten_anh(du_lieu, if mime == MIME_PDF { "pdf" } else { "jpg" });
        if !self.da_co.lock().unwrap_or_else(|e| e.into_inner()).contains(&ten) {
            json(agent(300).post(&format!("{GCS}/upload/storage/v1/b/{}/o?uploadType=media&name={}", ma_url(self.bucket), ma_url(&ten))).header("Authorization", bearer(self.token)).header("Content-Type", mime).send(du_lieu))?;
            self.da_co.lock().unwrap_or_else(|e| e.into_inner()).insert(ten.clone());
            self.tai_moi.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(format!("gs://{}/{ten}", self.bucket))
    }
}

const MIME_PDF: &str = "application/pdf";

/// Thân yêu cầu của lô: như gọi trực tiếp, ảnh / PDF trỏ file trên bucket thay vì nhúng base64.
fn than_lo(kn: &KetNoi, cau_lenh: &str, uri: &str, mime: &str) -> Value {
    let mut v = kn.than_vertex(cau_lenh, &[]);
    v["contents"][0]["parts"][1] = json!({ "fileData": { "mimeType": mime, "fileUri": uri } });
    v
}

/// 1 dòng JSONL của lô. Gemini đời ≤ 2 xin kèm logprobs như gọi trực tiếp (chấm điểm tin cậy từng ô lúc nhận; không
/// tốn thêm token); đời 3 trở lên Google từ chối logprobs nên không xin.
fn dong_lo(kn: &KetNoi, k: &str, mut than: Value) -> Value {
    if kn.co_logprobs() {
        than["generationConfig"]["responseLogprobs"] = json!(true);
        than["generationConfig"]["logprobs"] = json!(super::diem_tin_cay::SO_PHUONG_AN);
    }
    json!({ "key": k, "request": than })
}

/// Mô hình "thu thập": không gọi mô hình, tải ảnh trang lên bucket và ghi mỗi trang thành 1 dòng JSONL của lô (bỏ trang
/// trùng).
struct ThuThap<'a> {
    kn: &'a KetNoi,
    anh: Option<&'a NoiAnh<'a>>,
    ra: Mutex<(BufWriter<std::fs::File>, HashSet<String>)>,
}

impl MoHinhDoc for ThuThap<'_> {
    fn xin_khung(&self) -> bool {
        self.kn.xin_khung
    }

    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        let k = khoa(cau_lenh, jpeg);
        if self.ra.lock().unwrap_or_else(|e| e.into_inner()).1.contains(&k) {
            return Ok("{}".into());
        }
        // Tải ảnh ngoài khoá ghi: các luồng tải song song
        let than = match self.anh {
            Some(a) => than_lo(self.kn, cau_lenh, &a.dat(jpeg, "image/jpeg").map_err(|e| LoiDoc::Mang(format!("Tải ảnh trang lên bucket lỗi: {e}")))?, "image/jpeg"),
            None => self.kn.than_vertex(cau_lenh, jpeg),
        };
        let mut g = self.ra.lock().unwrap_or_else(|e| e.into_inner());
        if g.1.insert(k.clone()) {
            writeln!(g.0, "{}", dong_lo(self.kn, &k, than)).map_err(|e| LoiDoc::TraLoi(format!("Không ghi được file lô tạm: {e}")))?;
        }
        Ok("{}".into())
    }

    /// File trên kho public: dòng lô trỏ thẳng `gs://…pdf`, không tải gì lên bucket lô.
    fn doc_url(&self, cau_lenh: &str, url: &str) -> Result<String, LoiDoc> {
        let k = khoa(cau_lenh, url.as_bytes());
        let mut g = self.ra.lock().unwrap_or_else(|e| e.into_inner());
        if g.1.insert(k.clone()) {
            let than = self.kn.than_vertex_url(cau_lenh, url);
            writeln!(g.0, "{}", dong_lo(self.kn, &k, than)).map_err(|e| LoiDoc::TraLoi(format!("Không ghi được file lô tạm: {e}")))?;
        }
        Ok("{}".into())
    }

    /// File trên máy: PDF các trang cần đọc tải lên bucket (theo băm, đã có thì bỏ qua), dòng lô trỏ `gs://…pdf`.
    fn nhan_pdf(&self) -> bool {
        true
    }

    fn doc_pdf(&self, cau_lenh: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
        let k = khoa(cau_lenh, pdf);
        if self.ra.lock().unwrap_or_else(|e| e.into_inner()).1.contains(&k) {
            return Ok("{}".into());
        }
        let than = match self.anh {
            Some(a) => than_lo(self.kn, cau_lenh, &a.dat(pdf, MIME_PDF).map_err(|e| LoiDoc::Mang(format!("Tải PDF lên bucket lỗi: {e}")))?, MIME_PDF),
            None => self.kn.than_vertex_pdf(cau_lenh, pdf),
        };
        let mut g = self.ra.lock().unwrap_or_else(|e| e.into_inner());
        if g.1.insert(k.clone()) {
            writeln!(g.0, "{}", dong_lo(self.kn, &k, than)).map_err(|e| LoiDoc::TraLoi(format!("Không ghi được file lô tạm: {e}")))?;
        }
        Ok("{}".into())
    }
}

/// Trả lời của lô theo khoá trang: JSON `response` dạng chữ (`Err` = Google báo lỗi riêng yêu cầu đó). Giữ chữ thay vì
/// cây `Value`: lô vài chục nghìn trang kèm logprobs ~2–3 GB chữ, dựng cây cả lô tốn gấp mấy lần RAM; phân tích khi đọc từng trang.
pub type KetQuaLo = HashMap<String, Result<String, String>>;

/// Mô hình "trả sẵn": trả lời của lô theo khoá trang (`Err` = Google báo lỗi riêng yêu cầu đó).
pub struct TraSan {
    kq: KetQuaLo,
    dem: Arc<DemToken>,
    /// Câu lệnh lúc gửi có xin khung (`Lo::xin_khung`) — dựng lại đúng câu lệnh để khớp khoá.
    xin_khung: bool,
    /// Đối chiếu OCR lúc nhận (cấu hình mô hình hiện tại); `None` = tắt.
    ocr: Option<super::ocr_document_ai::BoDocOcr>,
}

impl TraSan {
    pub fn moi(kq: KetQuaLo, dem: Arc<DemToken>) -> Self {
        Self { kq, dem, xin_khung: false, ocr: None }
    }

    /// Lô đã xin khung vùng giá trị (`Lo::xin_khung`) và bộ đọc OCR để đối chiếu khi nhận.
    pub fn voi(mut self, xin_khung: bool, ocr: Option<super::ocr_document_ai::BoDocOcr>) -> Self {
        self.xin_khung = xin_khung;
        self.ocr = ocr;
        self
    }
}

impl MoHinhDoc for TraSan {
    fn xin_khung(&self) -> bool {
        self.xin_khung
    }

    fn bo_doc_ocr(&self) -> Option<&super::ocr_document_ai::BoDocOcr> {
        self.ocr.as_ref()
    }

    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        match self.kq.get(&khoa(cau_lenh, jpeg)) {
            None => Err(LoiDoc::TraLoi("Lô không có kết quả cho trang này (cấu hình ảnh hoặc loại tài liệu đã đổi sau khi gửi?) — đọc lại file này trực tiếp".into())),
            Some(Err(e)) => Err(LoiDoc::TraLoi(format!("Google báo lỗi trong lô: {e}"))),
            Some(Ok(s)) => {
                let v: Value = serde_json::from_str(s).map_err(|e| LoiDoc::TraLoi(format!("Trả lời của lô hỏng: {e}")))?;
                self.dem.cong(&v);
                noi_dung_vertex(&v)
            }
        }
    }

    fn doc_url(&self, cau_lenh: &str, url: &str) -> Result<String, LoiDoc> {
        self.doc(cau_lenh, url.as_bytes())
    }

    fn nhan_pdf(&self) -> bool {
        true
    }

    fn doc_pdf(&self, cau_lenh: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
        self.doc(cau_lenh, pdf)
    }
}

/// Đọc `predictions.jsonl` từng dòng: khoá → trả lời (hoặc lỗi riêng của yêu cầu đó). Đọc theo luồng vì file kết quả
/// của lô lớn (vài chục nghìn file, Google chép lại cả yêu cầu vào mỗi dòng) vượt vài GB; mỗi dòng chỉ giữ phần trả lời.
pub fn doc_ket_qua(noi_dung: impl BufRead, vao: &mut KetQuaLo) -> std::io::Result<()> {
    for d in noi_dung.lines() {
        let d = d?;
        if d.trim().is_empty() {
            continue;
        }
        let Ok(mut v) = serde_json::from_str::<Value>(&d) else { continue };
        let Some(k) = v["key"].as_str().map(str::to_string) else { continue };
        let loi = v["status"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string);
        vao.insert(k, loi.map_or_else(|| Ok(v["response"].to_string()), Err));
    }
    Ok(())
}

fn agent(giay: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(giay))).http_status_as_error(false).build().into()
}

/// Trả lời HTTP → chữ; mã lỗi → thông báo dễ hiểu.
fn than(kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<String, String> {
    let mut ph = kq.map_err(|e| format!("Không kết nối được Google: {e}"))?;
    let ma = ph.status().as_u16();
    let s = ph.body_mut().with_config().limit(2 << 30).read_to_string().map_err(|e| format!("Đọc trả lời của Google lỗi: {e}"))?;
    if (200..300).contains(&ma) {
        return Ok(s);
    }
    let v: Value = serde_json::from_str(&s).unwrap_or(Value::Null);
    let tb = v["error"]["message"].as_str().map(str::to_string).unwrap_or_else(|| s.chars().take(200).collect());
    Err(match ma {
        401 | 403 => format!("Service account thiếu quyền — cần vai trò Vertex AI User và Storage Object Admin trên bucket ({tb})"),
        404 => format!("Không tìm thấy — kiểm tra tên bucket / vùng / model ({tb})"),
        _ => format!("Google báo lỗi {ma}: {tb}"),
    })
}

fn json(kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let s = than(kq)?;
    Ok(serde_json::from_str(&s).unwrap_or(Value::Null))
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

/// Tên các object trong bucket bắt đầu bằng `tien_to`.
fn liet_ke(token: &str, bucket: &str, tien_to: &str) -> Result<Vec<String>, String> {
    let mut ds = Vec::new();
    let mut trang = String::new();
    loop {
        let url = format!("{GCS}/storage/v1/b/{}/o?prefix={}&fields=items(name),nextPageToken{}", ma_url(bucket), ma_url(tien_to), if trang.is_empty() { String::new() } else { format!("&pageToken={}", ma_url(&trang)) });
        let v = json(agent(60).get(&url).header("Authorization", bearer(token)).call())?;
        ds.extend(v["items"].as_array().into_iter().flatten().filter_map(|o| o["name"].as_str().map(str::to_string)));
        match v["nextPageToken"].as_str() {
            Some(t) => trang = t.to_string(),
            None => return Ok(ds),
        }
    }
}

/// Chuẩn bị + gửi lô: render các trang cần đọc của `files` (`song_song` luồng), ghi JSONL, tải lên bucket, tạo job.
/// `tien_do(n)`: đã chuẩn bị xong n file. `dung` bật → bỏ lô, không gửi.
#[allow(clippy::too_many_arguments)]
pub fn gui(cfg: &CauHinhLo, kn: &KetNoi, files: &[(usize, PathBuf)], loai: &LoaiTaiLieu, anh: &CauHinhAnh, song_song: usize, dung: &AtomicBool, tien_do: &(dyn Fn(usize) + Sync)) -> Result<Lo, String> {
    cfg.kiem()?;
    // Kiểm khoá trước khi render cả nghìn trang
    let (token, du_an) = token_sa(&cfg.file_khoa, PHAM_VI)?;
    let tam = std::env::temp_dir().join(format!("sohoa-sm-lo-{}-{}.jsonl", std::process::id(), crate::chung::moc_sua::bay_gio_ms()));
    let ket_qua = (|| {
        let f = std::fs::File::create(&tam).map_err(|e| format!("Không tạo được file lô tạm: {e}"))?;
        let bucket = cfg.bucket();
        // Ảnh đã có trên bucket (lần gửi trước): khỏi tải lại
        let da_co: HashSet<String> = liet_ke(&token, bucket, THU_MUC_ANH)?.into_iter().collect();
        let noi_anh = NoiAnh { token: &token, bucket, da_co: Mutex::new(da_co), tai_moi: Default::default() };
        let tt = ThuThap { kn, anh: Some(&noi_anh), ra: Mutex::new((BufWriter::new(f), HashSet::new())) };
        let (tx, rx) = mpsc::channel();
        let mut loi_dau = None;
        std::thread::scope(|s| {
            s.spawn(|| chay_hang(files, loai, anh, &tt, song_song.max(2), dung, &tx));
            let mut n = 0;
            for sk in rx.iter() {
                match sk {
                    SuKien::Xong(..) => {
                        n += 1;
                        tien_do(n);
                    }
                    SuKien::Loi(_, e) => {
                        n += 1;
                        tien_do(n);
                        loi_dau.get_or_insert(e);
                    }
                    SuKien::DungSom(e) => {
                        loi_dau = Some(e);
                    }
                    SuKien::HetHang => break,
                    _ => {}
                }
            }
        });
        if dung.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Đã dừng — lô chưa gửi".to_string());
        }
        // Ảnh không lên được bucket: lô thiếu trang → không gửi
        if let Some(e) = loi_dau.filter(|e| e.contains("bucket")) {
            return Err(e);
        }
        let (mut w, khoa) = tt.ra.into_inner().unwrap_or_else(|e| e.into_inner());
        w.flush().map_err(|e| format!("Không ghi được file lô tạm: {e}"))?;
        drop(w);
        if khoa.is_empty() {
            return Err("Không có trang nào đọc được để gửi (PDF lỗi?)".to_string());
        }
        let thu_muc = format!("sohoa-sm/lo-{}/", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"));
        let ten_vao = format!("{thu_muc}dau_vao.jsonl");
        let f = std::fs::File::open(&tam).map_err(|e| format!("Không mở được file lô tạm: {e}"))?;
        json(agent(3600).post(&format!("{GCS}/upload/storage/v1/b/{}/o?uploadType=media&name={}", ma_url(bucket), ma_url(&ten_vao))).header("Authorization", bearer(&token)).header("Content-Type", "application/jsonl").send(f))?;
        let job = json!({
            "displayName": format!("sohoa-sm {}", loai.ten),
            "model": format!("publishers/google/models/{}", kn.model),
            "inputConfig": { "instancesFormat": "jsonl", "gcsSource": { "uris": [format!("gs://{bucket}/{ten_vao}")] } },
            "outputConfig": { "predictionsFormat": "jsonl", "gcsDestination": { "outputUriPrefix": format!("gs://{bucket}/{thu_muc}ket_qua/") } },
        });
        let v = json(agent(60).post(&format!("https://{}/v1/projects/{du_an}/locations/{}/batchPredictionJobs", cfg.host(), cfg.vung())).header("Authorization", bearer(&token)).header("Content-Type", "application/json").send(job.to_string()))?;
        let ten = v["name"].as_str().ok_or("Google không trả tên job")?.to_string();
        Ok(Lo {
            job: ten,
            host: cfg.host(),
            bucket: bucket.into(),
            thu_muc,
            model: kn.model.clone(),
            loai: loai.ten.clone(),
            files: files.iter().map(|(_, p)| p.clone()).collect(),
            so_yeu_cau: khoa.len(),
            anh_moi: noi_anh.tai_moi.load(std::sync::atomic::Ordering::Relaxed),
            da_bao_xong: false,
            xin_khung: kn.xin_khung,
            gui_luc: chrono::Local::now().format("%H:%M %d/%m").to_string(),
            gui_ms: crate::chung::moc_sua::bay_gio_ms(),
            trang_thai: v["state"].as_str().unwrap_or("JOB_STATE_PENDING").into(),
            loi: None,
        })
    })();
    let _ = std::fs::remove_file(&tam);
    ket_qua
}

/// Trạng thái job (`JOB_STATE_…`) + thông báo lỗi của Google nếu có.
pub fn trang_thai(file_khoa: &str, lo: &Lo) -> Result<(String, Option<String>), String> {
    let (token, _) = token_sa(file_khoa, PHAM_VI)?;
    let v = json(agent(60).get(&format!("https://{}/v1/{}", lo.host, lo.job)).header("Authorization", bearer(&token)).call())?;
    Ok((v["state"].as_str().unwrap_or_default().to_string(), v["error"]["message"].as_str().map(str::to_string)))
}

/// Tải kết quả của lô đã xong.
pub fn nhan(file_khoa: &str, lo: &Lo) -> Result<KetQuaLo, String> {
    let (token, _) = token_sa(file_khoa, PHAM_VI)?;
    let mut kq = HashMap::new();
    for ten in liet_ke(&token, &lo.bucket, &format!("{}ket_qua/", lo.thu_muc))?.iter().filter(|t| t.ends_with(".jsonl")) {
        // Mỗi file lấy token mới: tải file vài GB có thể quá 1 giờ, token cũ hết hạn ở file sau
        let (token, _) = token_sa(file_khoa, PHAM_VI)?;
        let ph = agent(6 * 3600).get(&format!("{GCS}/storage/v1/b/{}/o/{}?alt=media", ma_url(&lo.bucket), ma_url(ten))).header("Authorization", bearer(&token)).call();
        let ph = match ph {
            Ok(p) if p.status().is_success() => p,
            loi => return Err(than(loi).err().unwrap_or_else(|| "Google trả lời rỗng".into())),
        };
        doc_ket_qua(BufReader::with_capacity(1 << 20, ph.into_body().into_reader()), &mut kq).map_err(|e| format!("Đọc trả lời của Google lỗi: {e}"))?;
    }
    if kq.is_empty() {
        return Err("Lô đã xong nhưng chưa thấy file kết quả trên bucket — thử lại sau ít phút".into());
    }
    Ok(kq)
}

/// Huỷ job nếu Google chưa xong. File lô trên bucket giữ nguyên (ảnh trang dùng lại cho lần gửi sau).
pub fn huy(file_khoa: &str, lo: &Lo) -> Result<(), String> {
    if lo.xong() || lo.hong() {
        return Ok(());
    }
    let (token, _) = token_sa(file_khoa, PHAM_VI)?;
    json(agent(60).post(&format!("https://{}/v1/{}:cancel", lo.host, lo.job)).header("Authorization", bearer(&token)).header("Content-Type", "application/json").send("{}")).map(|_| ())
}

/// Bucket của project trong file khoá service account: (project, tên các bucket).
pub fn ds_bucket(file_khoa: &str) -> Result<(String, Vec<String>), String> {
    let (token, du_an) = token_sa(file_khoa, PHAM_VI)?;
    let v = json(agent(60).get(&format!("{GCS}/storage/v1/b?project={}&fields=items(name)", ma_url(&du_an))).header("Authorization", bearer(&token)).call())?;
    let ds = v["items"].as_array().into_iter().flatten().filter_map(|b| b["name"].as_str().map(str::to_string)).collect();
    Ok((du_an, ds))
}

/// Nút "Test kết nối" của lô: khoá đọc được, bucket ghi / xoá được, service account được xem job Vertex ở vùng đã chọn,
/// và gọi thử `model` một lần (vài token) để biết model có ở vùng này không.
pub fn kiem_tra(cfg: &CauHinhLo, model: &str) -> Result<String, String> {
    cfg.kiem()?;
    let (token, du_an) = token_sa(&cfg.file_khoa, PHAM_VI)?;
    let bucket = cfg.bucket();
    let ten = "sohoa-sm/kiem-tra-lo.txt";
    json(agent(60).post(&format!("{GCS}/upload/storage/v1/b/{}/o?uploadType=media&name={}", ma_url(bucket), ma_url(ten))).header("Authorization", bearer(&token)).header("Content-Type", "text/plain").send("ok"))?;
    than(agent(60).delete(&format!("{GCS}/storage/v1/b/{}/o/{}", ma_url(bucket), ma_url(ten))).header("Authorization", bearer(&token)).call())?;
    json(agent(60).get(&format!("https://{}/v1/projects/{du_an}/locations/{}/batchPredictionJobs?pageSize=1", cfg.host(), cfg.vung())).header("Authorization", bearer(&token)).call())?;
    let model = model.trim();
    let hoi = json!({ "contents": [{ "role": "user", "parts": [{ "text": "ok" }] }], "generationConfig": { "maxOutputTokens": 16 } });
    json(agent(60).post(&format!("https://{}/v1/projects/{du_an}/locations/{}/publishers/google/models/{}:generateContent", cfg.host(), cfg.vung(), ma_url(model))).header("Authorization", bearer(&token)).header("Content-Type", "application/json").send(hoi.to_string()))
        .map_err(|e| format!("Model {model} không gọi được ở vùng {}: {e}", cfg.vung()))?;
    Ok(format!("Kết nối tốt: project {du_an}, bucket {bucket} ghi / xoá được, model {model} gọi được ở vùng {}", cfg.vung()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::boc_tach::core::mo_hinh::NhaCungCap;

    #[test]
    fn khoa_theo_cau_lenh_va_anh() {
        assert_eq!(khoa("a", b"x"), khoa("a", b"x"));
        assert_ne!(khoa("a", b"x"), khoa("a", b"y"));
        assert_ne!(khoa("a", b"x"), khoa("b", b"x"));
        assert_eq!(khoa("a", b"x").len(), 32);
    }

    #[test]
    fn tra_san_theo_khoa_va_dem_token() {
        let mut kq = HashMap::new();
        let dong = format!(
            "{}\n{}\n",
            json!({ "key": khoa("trang 1", b"\xFF\xD8a"), "status": "", "response": { "candidates": [{ "content": { "parts": [{ "text": "{\"a\":1}" }] }, "finishReason": "STOP" }], "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 3, "thoughtsTokenCount": 2 } } }),
            json!({ "key": khoa("trang 2", b"\xFF\xD8a"), "status": "Bad image" }),
        );
        doc_ket_qua(dong.as_bytes(), &mut kq).unwrap();
        let dem = Arc::new(DemToken::default());
        let ts = TraSan::moi(kq, dem.clone());
        assert_eq!(ts.doc("trang 1", b"\xFF\xD8a").unwrap(), "{\"a\":1}");
        assert_eq!(dem.doc(), (10, 5, 1));
        assert!(matches!(ts.doc("trang 2", b"\xFF\xD8a"), Err(LoiDoc::TraLoi(e)) if e.contains("Bad image")));
        assert!(matches!(ts.doc("trang 3", b"\xFF\xD8a"), Err(LoiDoc::TraLoi(e)) if e.contains("không có kết quả")));
    }

    #[test]
    fn thu_thap_bo_trang_trung_va_than_vertex() {
        let tam = std::env::temp_dir().join(format!("dema4_lo_thu_thap_{}.jsonl", std::process::id()));
        let kn = KetNoi::moi(NhaCungCap::Gemini, "", "", "gemini-3.7-flash").vertex();
        let tt = ThuThap { kn: &kn, anh: None, ra: Mutex::new((BufWriter::new(std::fs::File::create(&tam).unwrap()), HashSet::new())) };
        tt.doc("c", b"\xFF\xD81").unwrap();
        tt.doc("c", b"\xFF\xD81").unwrap();
        tt.doc("c", b"\xFF\xD82").unwrap();
        let (mut w, k) = tt.ra.into_inner().unwrap();
        w.flush().unwrap();
        assert_eq!(k.len(), 2);
        let s = std::fs::read_to_string(&tam).unwrap();
        let _ = std::fs::remove_file(&tam);
        assert_eq!(s.lines().count(), 2);
        let v: Value = serde_json::from_str(s.lines().next().unwrap()).unwrap();
        assert_eq!(v["key"], khoa("c", b"\xFF\xD81"));
        assert_eq!(v["request"]["contents"][0]["parts"][0]["text"], "c");
        assert!(v["request"]["generationConfig"]["maxOutputTokens"].is_number());
    }

    #[test]
    fn dong_lo_xin_logprobs_chi_gemini_doi_2() {
        let co = |model: &str| {
            let kn = KetNoi::moi(NhaCungCap::Gemini, "", "", model).vertex();
            let v = dong_lo(&kn, "k", kn.than_vertex("c", b"x"));
            assert_eq!(v["key"], "k");
            let g = &v["request"]["generationConfig"];
            assert_eq!(g["responseLogprobs"].is_null(), g["logprobs"].is_null(), "{model}: phải có đủ cả hai hoặc không cái nào");
            g["responseLogprobs"] == json!(true)
        };
        assert!(co("gemini-2.5-flash"));
        assert!(!co("gemini-3.7-flash"), "đời 3: Google báo 400 Logprobs is not supported");
    }

    /// Chạy thật với Google (tốn vài token): `SOHOA_LO_KHOA=<file khoá SA> SOHOA_LO_BUCKET=<bucket>
    /// cargo test --release lo_vertex::tests::gui_lo_that -- --ignored --nocapture`. Chờ tối đa 30 phút.
    #[test]
    #[ignore]
    fn gui_lo_that() {
        let (Ok(file_khoa), Ok(bucket)) = (std::env::var("SOHOA_LO_KHOA"), std::env::var("SOHOA_LO_BUCKET")) else { return };
        let cfg = CauHinhLo { file_khoa, bucket, vung: std::env::var("SOHOA_LO_VUNG").unwrap_or_default() };
        println!("{}", kiem_tra(&cfg, NhaCungCap::Gemini.ds_model()[0]).unwrap());
        let d = std::env::temp_dir().join(format!("dema4_lo_that_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&d.join("a.pdf"), 2);
        let files = vec![(0, d.join("a.pdf"))];
        let loai = &crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san()[0];
        let anh = CauHinhAnh { dpi: 100.0, canh_toi_da: 1024, chat_luong: 80, ..Default::default() };
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "", NhaCungCap::Gemini.ds_model()[0]).vertex();
        kn.max_tokens = 2048;
        let mut lo = gui(&cfg, &kn, &files, loai, &anh, 2, &AtomicBool::new(false), &|_| {}).unwrap();
        println!("đã gửi {} ({} yêu cầu)", lo.job, lo.so_yeu_cau);
        let bat_dau = std::time::Instant::now();
        while !lo.xong() && !lo.hong() && bat_dau.elapsed() < Duration::from_secs(1800) {
            std::thread::sleep(Duration::from_secs(30));
            let (tt, loi) = trang_thai(&cfg.file_khoa, &lo).unwrap();
            println!("{}s {tt} {loi:?}", bat_dau.elapsed().as_secs());
            lo.trang_thai = tt;
        }
        assert!(lo.xong(), "lô không xong: {}", lo.trang_thai);
        let kq = nhan(&cfg.file_khoa, &lo).unwrap();
        assert_eq!(kq.len(), lo.so_yeu_cau);
        let dem = Arc::new(DemToken::default());
        let (tx, rx) = mpsc::channel();
        chay_hang(&files, loai, &anh, &TraSan::moi(kq, dem.clone()), 2, &AtomicBool::new(false), &tx);
        let sk: Vec<SuKien> = rx.try_iter().collect();
        println!("{sk:?}\ntoken {:?}", dem.doc());
        assert!(sk.iter().any(|s| matches!(s, SuKien::Xong(0, _)) || matches!(s, SuKien::Loi(0, e) if e.contains("JSON"))), "trả sẵn đúng trang");
        huy(&cfg.file_khoa, &lo).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Thu thập yêu cầu lô cho 1 file máy (gửi PDF): (khoá, câu lệnh) từng dòng JSONL.
    fn thu_thap(kn: &KetNoi, pdf: &Path) -> Vec<(String, String)> {
        let tam = std::env::temp_dir().join(format!("dema4_lo_khung_{}_{}.jsonl", std::process::id(), kn.xin_khung));
        let tt = ThuThap { kn, anh: None, ra: Mutex::new((BufWriter::new(std::fs::File::create(&tam).unwrap()), HashSet::new())) };
        let (tx, _rx) = mpsc::channel();
        let loai = &crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san()[0];
        chay_hang(&[(0, pdf.to_path_buf())], loai, &CauHinhAnh { gui_pdf: true, ..Default::default() }, &tt, 1, &AtomicBool::new(false), &tx);
        let (mut w, _) = tt.ra.into_inner().unwrap();
        w.flush().unwrap();
        drop(w);
        let s = std::fs::read_to_string(&tam).unwrap();
        let _ = std::fs::remove_file(&tam);
        s.lines().map(|d| serde_json::from_str::<Value>(d).unwrap()).map(|v| (v["key"].as_str().unwrap().to_string(), v["request"]["contents"][0]["parts"][0]["text"].as_str().unwrap().to_string())).collect()
    }

    /// Nhận lô bằng `ts`: kết quả đọc file 0 (hoặc lỗi).
    fn nhan_1(ts: &TraSan, pdf: &Path) -> Result<crate::chuc_nang::boc_tach::core::chay::KetQua, String> {
        let (tx, rx) = mpsc::channel();
        let loai = &crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san()[0];
        chay_hang(&[(0, pdf.to_path_buf())], loai, &CauHinhAnh { gui_pdf: true, ..Default::default() }, ts, 1, &AtomicBool::new(false), &tx);
        rx.try_iter().find_map(|s| match s {
            SuKien::Xong(0, kq) => Some(Ok(kq)),
            SuKien::Loi(0, e) => Some(Err(e)),
            _ => None,
        }).unwrap()
    }

    #[test]
    fn lo_xin_khung_va_doi_chieu_ocr_khi_nhan() {
        use crate::chuc_nang::boc_tach::core::ocr_document_ai::BoDocOcr;
        let d = std::env::temp_dir().join(format!("dema4_lo_ocr_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pdf = d.join("a.pdf");
        crate::chung::thu_nghiem::tao_pdf(&pdf, 2);
        // Gửi: model đời ≥ 3 + bật "Lấy vùng" → câu lệnh lô có khoá khung; tắt → không
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "", "gemini-3.7-flash").vertex();
        assert!(!thu_thap(&kn, &pdf)[0].1.contains("_box_2d"));
        kn.xin_khung = true;
        let yc = thu_thap(&kn, &pdf);
        assert_eq!(yc.len(), 1);
        assert!(yc[0].1.contains("so_ky_hieu_box_2d") && yc[0].1.contains("_box_2d_trang"));
        // Kết quả lô (Google giữ khoá): giá trị + khung trang 2
        let tl = r#"{"loai_van_ban": "Báo cáo", "so_ky_hieu": "Số 36/BC-NTTS", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "", "so_trang_pdf": "2", "so_ky_hieu_box_2d": [100, 200, 150, 600], "so_ky_hieu_box_2d_trang": 2, "tac_gia_box_2d": "sai"}"#;
        let tra = json!({ "candidates": [{ "content": { "parts": [{ "text": tl }] }, "finishReason": "STOP" }] });
        let kq_lo = || HashMap::from([(yc[0].0.clone(), Ok(tra.to_string()))]);
        let dem = Arc::new(DemToken::default());
        // Lô gửi kèm khung nhưng nhận như lô cũ (không cờ) → câu lệnh khác, không khớp khoá: cờ phải lưu trong Lo
        assert!(nhan_1(&TraSan::moi(kq_lo(), dem.clone()), &pdf).unwrap_err().contains("không có kết quả"));
        // Tắt OCR: không gọi Document AI; khung mô hình (ước lượng, trang 2) có, giá trị không lẫn khung
        let kq = nhan_1(&TraSan::moi(kq_lo(), dem.clone()).voi(true, None), &pdf).unwrap();
        assert_eq!(kq.gia_tri[1], "36/BC-NTTS");
        assert!(kq.vung[1].as_ref().is_some_and(|v| v.uoc_luong && v.trang == 2));
        assert_eq!(kq.vung[3], None);
        assert!(kq.canh_bao_ocr.is_none());
        // Bật OCR lúc nhận (kết quả lô đã về, OCR chạy sau rồi ghép): khung OCR khớp thay khung ước lượng
        let ocr = json!({ "document": { "text": "Số: 36/BC-NTTS\n", "pages": [{ "tokens": [
            { "layout": { "textAnchor": { "textSegments": [{ "endIndex": "3" }] }, "confidence": 0.99, "boundingPoly": { "normalizedVertices": [{ "x": 0.1, "y": 0.1 }, { "x": 0.15, "y": 0.1 }, { "x": 0.15, "y": 0.12 }, { "x": 0.1, "y": 0.12 }] } } },
            { "layout": { "textAnchor": { "textSegments": [{ "startIndex": "4", "endIndex": "14" }] }, "confidence": 0.99, "boundingPoly": { "normalizedVertices": [{ "x": 0.16, "y": 0.1 }, { "x": 0.3, "y": 0.1 }, { "x": 0.3, "y": 0.12 }, { "x": 0.16, "y": 0.12 }] } } }
        ], "symbols": [] }] } });
        let (dia_chi, nhan) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia(vec![(200, vec![], ocr.to_string())]);
        let bo = |goc: &str| Some(BoDocOcr { goc: goc.into(), token_san: Some(("tk".into(), "du-an".into())), ..BoDocOcr::moi("", "us/1") });
        let kq = nhan_1(&TraSan::moi(kq_lo(), dem.clone()).voi(true, bo(&dia_chi)), &pdf).unwrap();
        let v = kq.vung[1].clone().unwrap();
        assert!(!v.uoc_luong && v.trang == 1, "{v:?}");
        assert!(kq.diem[1].as_ref().is_some_and(|d| d.diem >= 98));
        let than: Value = { let yc = nhan.recv().unwrap(); serde_json::from_str(&yc[yc.find("\r\n\r\n").unwrap() + 4..]).unwrap() };
        assert_eq!(than["processOptions"]["individualPageSelector"]["pages"], json!([1, 2]), "OCR đúng 2 trang đã gửi trong lô");
        // OCR lỗi: dòng vẫn có giá trị và khung ước lượng, kèm cảnh báo
        let kq = nhan_1(&TraSan::moi(kq_lo(), dem).voi(true, bo("http://127.0.0.1:9")), &pdf).unwrap();
        assert_eq!(kq.gia_tri[1], "36/BC-NTTS");
        assert!(kq.canh_bao_ocr.as_deref().is_some_and(|c| c.starts_with("Không đối chiếu được OCR: ")));
        assert!(kq.vung[1].as_ref().is_some_and(|v| v.uoc_luong));
        // Lô cũ (không có trường xin_khung) vẫn đọc được, mặc định không khung
        let cu: Lo = serde_json::from_str(r#"{"job":"j","host":"h","bucket":"b","thu_muc":"t/","model":"m","loai":"l","files":[],"so_yeu_cau":1,"gui_luc":"g","trang_thai":"JOB_STATE_SUCCEEDED"}"#).unwrap();
        assert!(!cu.xin_khung);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn than_lo_tro_anh_tren_bucket() {
        let kn = KetNoi::moi(NhaCungCap::Gemini, "", "", "gemini-3.7-flash").vertex();
        let v = than_lo(&kn, "c", "gs://b/sohoa-sm/anh/x.jpg", "image/jpeg");
        assert_eq!(v["contents"][0]["parts"][0]["text"], "c");
        assert_eq!(v["contents"][0]["parts"][1]["fileData"]["fileUri"], "gs://b/sohoa-sm/anh/x.jpg");
        assert!(v["contents"][0]["parts"][1].get("inline_data").is_none());
        assert_eq!(ten_anh(b"a", "jpg"), ten_anh(b"a", "jpg"));
        assert!(ten_anh(b"a", "jpg").starts_with(THU_MUC_ANH) && ten_anh(b"a", "jpg") != ten_anh(b"b", "jpg"));
        assert!(ten_anh(b"a", "pdf").ends_with(".pdf"));
    }

    #[test]
    fn cau_hinh_lo_vung_va_bucket() {
        let c = CauHinhLo { file_khoa: "k.json".into(), bucket: " gs://saomai/ ".into(), vung: String::new() };
        assert_eq!((c.vung(), c.host().as_str(), c.bucket()), ("global", "aiplatform.googleapis.com", "saomai"));
        let c = CauHinhLo { vung: "us-central1".into(), ..c };
        assert_eq!(c.host(), "us-central1-aiplatform.googleapis.com");
        assert!(CauHinhLo::default().kiem().is_err());
        let lo = Lo { job: "j".into(), host: "h".into(), bucket: "b".into(), thu_muc: "t/".into(), model: "m".into(), loai: "l".into(), files: vec![PathBuf::from("/a.pdf")], so_yeu_cau: 2, gui_luc: "g".into(), gui_ms: 0, trang_thai: "JOB_STATE_SUCCEEDED".into(), loi: None, anh_moi: 0, da_bao_xong: false, xin_khung: false };
        assert!(lo.xong() && !lo.hong());
        let s = serde_json::to_string(&[lo.clone()]).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Lo>>(&s).unwrap(), vec![lo]);
    }

    /// Chạy thật mọi cách gửi với Gemini xác thực JSON: trực tiếp (ảnh / PDF / PDF trang chọn / URL `gs://`) và theo lô
    /// (ảnh / PDF trên máy tải lên bucket, PDF trên bucket trỏ thẳng `gs://`). Mỗi trường hợp ghi 1 file Excel vào
    /// `DEMA4_E2E_RA`. Tốn tiền Gemini thật (vài file) và chờ lô tới `DEMA4_E2E_CHO` phút (mặc định 90).
    /// Chạy: DEMA4_E2E_KHOA=<file JSON> DEMA4_E2E_MAY=<thư mục PDF> DEMA4_E2E_GCS=gs://<bucket>/<thư mục> DEMA4_E2E_FILE=a.pdf,b.pdf
    ///       DEMA4_E2E_RA=<thư mục ghi Excel> [DEMA4_E2E_MODEL=gemini-2.5-flash] cargo test --release -- --ignored that_moi_cach_gui
    #[test]
    #[ignore = "gọi Gemini / Vertex thật, tốn tiền"]
    fn that_moi_cach_gui_truc_tiep_va_theo_lo() {
        use super::super::chay::KetQua;
        use super::super::excel::{self, DongExcel};
        use super::super::profile::{GioiHan, LoaiMoHinh, MoHinhKho};
        let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("thiếu {k}"));
        let (khoa_json, may, gcs, ra) = (env("DEMA4_E2E_KHOA"), PathBuf::from(env("DEMA4_E2E_MAY")), env("DEMA4_E2E_GCS"), PathBuf::from(env("DEMA4_E2E_RA")));
        let ten_file: Vec<String> = env("DEMA4_E2E_FILE").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let model = std::env::var("DEMA4_E2E_MODEL").unwrap_or_else(|_| "gemini-2.5-flash".into());
        let cho_phut: u64 = std::env::var("DEMA4_E2E_CHO").ok().and_then(|s| s.parse().ok()).unwrap_or(90);
        let (bucket, tien_to) = gcs.trim_start_matches("gs://").trim_end_matches('/').split_once('/').map(|(b, t)| (b.to_string(), format!("{t}/"))).expect("gs://bucket/thư mục");
        // File trên bucket phải có thật (cùng tên với file trên máy)
        let (token, _) = token_sa(&khoa_json, PHAM_VI).expect("khoá JSON đọc được");
        let tren_bucket: HashSet<String> = liet_ke(&token, &bucket, &tien_to).expect("liệt kê bucket").into_iter().collect();
        for t in &ten_file {
            assert!(tren_bucket.contains(&format!("{tien_to}{t}")), "gs://{bucket}/{tien_to}{t} không có trên bucket");
        }
        let kho = MoHinhKho { ma: "e2e".into(), ten: "Gemini JSON".into(), loai: LoaiMoHinh::Gemini, dia_chi: String::new(), model: model.clone(), vertex: true, lo_vung: String::new(), lo_file_khoa: khoa_json.clone(), xac_thuc_json: true, gui_anh: None, ocr: Default::default(), tat_suy_nghi: false };
        let g = GioiHan::default();
        let kn = kho.ket_noi(&g, "");
        let loai = super::super::loai_tai_lieu::co_san().remove(0);
        let f_may: Vec<(usize, PathBuf)> = ten_file.iter().enumerate().map(|(i, t)| (i, may.join(t))).collect();
        let f_gcs: Vec<(usize, PathBuf)> = ten_file.iter().enumerate().map(|(i, t)| (i, PathBuf::from(format!("{GCS}/{bucket}/{tien_to}{}", ma_url(t))))).collect();
        let anh = |gui_pdf: bool, trang: &str| CauHinhAnh { gui_pdf, trang: trang.into(), ..g.anh() };
        let chay = |files: &[(usize, PathBuf)], a: &CauHinhAnh, mh: &dyn MoHinhDoc| -> Vec<Result<KetQua, String>> {
            let (tx, rx) = mpsc::channel();
            let mut kq: Vec<Result<KetQua, String>> = files.iter().map(|_| Err("chưa đọc".to_string())).collect();
            std::thread::scope(|s| {
                s.spawn(|| chay_hang(files, &loai, a, mh, 4, &AtomicBool::new(false), &tx));
                for sk in rx.iter() {
                    match sk {
                        SuKien::Xong(i, k) => kq[i] = Ok(k),
                        SuKien::Loi(i, e) => kq[i] = Err(e),
                        SuKien::DungSom(e) => panic!("dừng sớm: {e}"),
                        SuKien::HetHang => break,
                        _ => {}
                    }
                }
            });
            kq
        };
        let mut loi = Vec::new();
        let mut bao = |ten: &str, files: &[(usize, PathBuf)], kq: Vec<Result<KetQua, String>>| {
            let dong: Vec<DongExcel> = files.iter().zip(&kq).map(|((_, p), k)| {
                let ten_file = p.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                match k {
                    Ok(k) => DongExcel { ten_file, ho_so: ten.into(), so_trang: k.so_trang, gia_tri: k.gia_tri.clone(), loi: None, diem: vec![] },
                    Err(e) => DongExcel { ten_file, ho_so: ten.into(), so_trang: 0, gia_tri: vec![String::new(); loai.truong.len()], loi: Some(e.clone()), diem: vec![] },
                }
            }).collect();
            let f = excel::ghi(&ra.join(format!("e2e_{ten}_boc_tach.xlsx")), &loai, &dong).expect("ghi Excel");
            for (d, k) in dong.iter().zip(&kq) {
                match k {
                    Ok(k) => eprintln!("[{ten}] {} · {} trang · token {}/{} · {}/{} trường · {:?}", d.ten_file, k.so_trang, k.token.0, k.token.1, k.so_co(), k.gia_tri.len(), &k.gia_tri[..2.min(k.gia_tri.len())]),
                    Err(e) => eprintln!("[{ten}] {} · LỖI {e}", d.ten_file),
                }
                if !k.as_ref().is_ok_and(|k| k.so_co() >= 3) {
                    loi.push(format!("{ten}/{}", d.ten_file));
                }
            }
            eprintln!("[{ten}] Excel: {}", f.display());
        };
        // Theo lô: gửi cả 3 trước (Google xử lý song song), rồi đọc trực tiếp trong lúc chờ
        let cfg_lo = CauHinhLo { file_khoa: khoa_json.clone(), bucket: bucket.clone(), vung: String::new() };
        let ca_lo: Vec<(&str, &Vec<(usize, PathBuf)>, CauHinhAnh)> = vec![("lo_may_anh", &f_may, anh(false, "")), ("lo_may_pdf", &f_may, anh(true, "")), ("lo_gcs_pdf", &f_gcs, anh(true, ""))];
        let mut lo_gui = Vec::new();
        for (ten, files, a) in &ca_lo {
            let lo = gui(&cfg_lo, &kn, files, &loai, a, 4, &AtomicBool::new(false), &|_| {}).unwrap_or_else(|e| panic!("{ten}: gửi lô lỗi: {e}"));
            eprintln!("[{ten}] đã gửi lô: {} yêu cầu, {} file mới lên bucket, {}", lo.so_yeu_cau, lo.anh_moi, lo.trang_thai);
            lo_gui.push(lo);
        }
        // Trực tiếp
        for (ten, files, a) in [("tt_may_anh", &f_may, anh(false, "")), ("tt_may_pdf", &f_may, anh(true, "")), ("tt_may_pdf_dau_cuoi", &f_may, anh(true, "đầu, cuối")), ("tt_gcs_pdf", &f_gcs, anh(true, ""))] {
            let kq = chay(files, &a, &kn);
            bao(ten, files, kq);
        }
        // Chờ lô
        let het = std::time::Instant::now() + Duration::from_secs(cho_phut * 60);
        for ((ten, files, a), mut lo) in ca_lo.into_iter().zip(lo_gui) {
            loop {
                let (tt, l) = trang_thai(&khoa_json, &lo).unwrap_or_else(|e| panic!("{ten}: trạng thái lô lỗi: {e}"));
                lo.trang_thai = tt;
                if lo.xong() || lo.hong() {
                    assert!(lo.xong(), "{ten}: lô kết thúc {}: {l:?}", lo.trang_thai);
                    break;
                }
                assert!(std::time::Instant::now() < het, "{ten}: quá {cho_phut} phút lô vẫn {}", lo.trang_thai);
                std::thread::sleep(Duration::from_secs(30));
            }
            let kq = nhan(&khoa_json, &lo).unwrap_or_else(|e| panic!("{ten}: nhận lô lỗi: {e}"));
            let tra = TraSan::moi(kq, kn.dem.clone());
            let kq = chay(files, &a, &tra);
            bao(ten, files, kq);
        }
        assert!(loi.is_empty(), "trường hợp lỗi / thiếu trường: {loi:?}");
    }

    /// Lô trên file GCS với model đời 3 + "Lấy vùng giá trị" (+ OCR nếu có `DEMA4_E2E_OCR`): in khung vùng, điểm tin cậy
    /// từng ô của lô, so với gọi trực tiếp cùng file. `DEMA4_E2E_KHOA=<file khoá SA> DEMA4_E2E_GCS=gs://<bucket>/<thư mục>
    /// DEMA4_E2E_FILE=a.pdf [DEMA4_E2E_MODEL=gemini-3.7-flash] [DEMA4_E2E_OCR=us/<mã>] cargo test -- --ignored that_lo_gcs_khung`
    #[test]
    #[ignore = "gọi Gemini / Vertex thật, tốn tiền"]
    fn that_lo_gcs_khung_va_diem() {
        use super::super::chay::KetQua;
        use super::super::profile::{DoiChieuOcr, GioiHan, LoaiMoHinh, MoHinhKho};
        let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("thiếu {k}"));
        let (khoa_json, gcs) = (env("DEMA4_E2E_KHOA"), env("DEMA4_E2E_GCS"));
        let ten_file: Vec<String> = env("DEMA4_E2E_FILE").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let model = std::env::var("DEMA4_E2E_MODEL").unwrap_or_else(|_| "gemini-3.7-flash".into());
        let bo_doc = std::env::var("DEMA4_E2E_OCR").unwrap_or_default();
        let (bucket, tien_to) = gcs.trim_start_matches("gs://").trim_end_matches('/').split_once('/').map(|(b, t)| (b.to_string(), format!("{t}/"))).expect("gs://bucket/thư mục");
        let ocr = DoiChieuOcr { bat: !bo_doc.is_empty(), bo_doc, tat_khung: false };
        let kho = MoHinhKho { ma: "e2e".into(), ten: "Gemini JSON".into(), loai: LoaiMoHinh::Gemini, dia_chi: String::new(), model: model.clone(), vertex: true, lo_vung: String::new(), lo_file_khoa: khoa_json.clone(), xac_thuc_json: true, gui_anh: None, ocr, tat_suy_nghi: false };
        let kn = kho.ket_noi(&GioiHan::default(), "");
        // Gemini đời 2.x không xin khung (khung rất lệch): vùng chỉ còn từ đối chiếu OCR
        assert_eq!(kn.xin_khung, kho.ly_do_khong_khung().is_none(), "{model}: xin khung theo đời model");
        let loai = super::super::loai_tai_lieu::co_san().remove(0);
        let files: Vec<(usize, PathBuf)> = ten_file.iter().enumerate().map(|(i, t)| (i, PathBuf::from(format!("{GCS}/{bucket}/{tien_to}{}", ma_url(t))))).collect();
        let anh = CauHinhAnh { gui_pdf: true, ..GioiHan::default().anh() };
        let chay = |mh: &dyn MoHinhDoc| -> Vec<Result<KetQua, String>> {
            let (tx, rx) = mpsc::channel();
            let mut kq: Vec<Result<KetQua, String>> = files.iter().map(|_| Err("chưa đọc".to_string())).collect();
            std::thread::scope(|s| {
                s.spawn(|| chay_hang(&files, &loai, &anh, mh, 2, &AtomicBool::new(false), &tx));
                for sk in rx.iter() {
                    match sk {
                        SuKien::Xong(i, k) => kq[i] = Ok(k),
                        SuKien::Loi(i, e) => kq[i] = Err(e),
                        SuKien::DungSom(e) => panic!("dừng sớm: {e}"),
                        SuKien::HetHang => break,
                        _ => {}
                    }
                }
            });
            kq
        };
        let in_kq = |ten: &str, kq: &[Result<KetQua, String>]| -> (usize, usize) {
            let (mut co_vung, mut co_diem) = (0, 0);
            for ((_, p), k) in files.iter().zip(kq) {
                let k = k.as_ref().unwrap_or_else(|e| panic!("[{ten}] {}: {e}", p.display()));
                eprintln!("[{ten}] {} · {} trang · cảnh báo OCR {:?}", p.display(), k.so_trang, k.canh_bao_ocr);
                for (i, t) in loai.truong.iter().enumerate() {
                    let v = k.vung.get(i).cloned().flatten();
                    let d = k.diem.get(i).cloned().flatten();
                    co_vung += v.is_some() as usize;
                    co_diem += d.is_some() as usize;
                    let gt: String = k.gia_tri[i].chars().take(40).collect();
                    let vung = v.map_or("—".to_string(), |v| format!("tr{} {}{}{:?}", v.trang, if v.uoc_luong { "ước lượng " } else { "OCR " }, if v.gan_dung { "gần đúng " } else { "" }, v.khung));
                    let diem = d.map_or("—".to_string(), |d| format!("{} {}", d.diem, d.ly_do));
                    eprintln!("  {:<14} {gt:<40} | vùng: {vung} | điểm: {diem}", t.bien);
                }
            }
            eprintln!("[{ten}] ô có vùng {co_vung}, ô có điểm {co_diem}");
            (co_vung, co_diem)
        };
        let cfg_lo = CauHinhLo { file_khoa: khoa_json.clone(), bucket, vung: String::new() };
        let mut lo = gui(&cfg_lo, &kn, &files, &loai, &anh, 2, &AtomicBool::new(false), &|_| {}).expect("gửi lô");
        eprintln!("đã gửi lô {} ({} yêu cầu), xin khung {}", lo.job, lo.so_yeu_cau, lo.xin_khung);
        assert_eq!(lo.xin_khung, kn.xin_khung, "cờ xin khung phải lưu trong lô");
        let tt = chay(&kn);
        let (tt_vung, tt_diem) = in_kq("trực tiếp", &tt);
        let het = std::time::Instant::now() + Duration::from_secs(90 * 60);
        loop {
            let (tt, l) = trang_thai(&khoa_json, &lo).expect("trạng thái lô");
            lo.trang_thai = tt;
            if lo.xong() || lo.hong() {
                assert!(lo.xong(), "lô kết thúc {}: {l:?}", lo.trang_thai);
                break;
            }
            assert!(std::time::Instant::now() < het, "quá 90 phút lô vẫn {}", lo.trang_thai);
            std::thread::sleep(Duration::from_secs(30));
        }
        let kq = nhan(&khoa_json, &lo).expect("nhận lô");
        let tra = TraSan::moi(kq, kn.dem.clone()).voi(lo.xin_khung, kn.ocr.clone());
        let (lo_vung, lo_diem) = in_kq("lô", &chay(&tra));
        eprintln!("TỔNG: trực tiếp vùng {tt_vung} điểm {tt_diem} · lô vùng {lo_vung} điểm {lo_diem}");
        assert!(lo_vung > 0 || (!kn.xin_khung && kn.ocr.is_none()), "lô không trả khung vùng nào");
    }
}
