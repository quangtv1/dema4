//! Gọi Google Document AI (Enterprise Document OCR) để đối chiếu kết quả mô hình đọc: OCR đúng các trang đã gửi mô hình
//! đọc cho file đó (cùng hàm chọn trang `chay::chon_trang_gui`), lấy văn bản + độ chắc + khung từng chữ / từng ký tự
//! (`doi_chieu_ocr` chấm điểm). Chi phí tính theo số trang OCR = số trang gửi mô hình.
//!
//! - Xác thực bằng chính file khoá service account của mô hình Gemini (phạm vi cloud-platform); khoá API không dùng được.
//! - Bộ đọc (processor) phải có sẵn trên project của khoá: app chỉ liệt kê (`liet_ke`), không tạo.
//! - Mỗi yêu cầu đồng bộ tối đa `TRANG_MOI_LAN` trang (giới hạn của Google): nhiều trang hơn thì chia khối, gọi lần lượt
//!   rồi ghép (giữ số trang gốc từng chữ).
//! - File trên máy: tách các trang của khối thành PDF gửi kèm (quá lớn → chia nhỏ khối; 1 trang vẫn quá → ảnh JPEG).
//!   File Cloud Storage: tải về để đếm trang / chọn trang như mô hình, rồi gửi đường dẫn `gs://` kèm chọn trang (không
//!   phải tải lên); lỗi thì gửi bản đã tải như file máy. URL khác: tải về như file máy.
//! - Giới hạn số yêu cầu OCR chạy cùng lúc trong cả app (`TOI_DA_DONG_THOI`); 429 / 503 chờ rồi thử lại.

use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use super::doi_chieu_ocr::VanBanOcr;
use super::mo_hinh::LoiDoc;

/// Số yêu cầu OCR chạy cùng lúc tối đa (cả app). Hạn mức mặc định của Document AI ~120 yêu cầu / phút / bộ đọc;
/// 1 trang A4 mất ~8 giây nên 8 luồng ≈ 60 yêu cầu / phút.
pub const TOI_DA_DONG_THOI: usize = 8;
/// Vùng mặc định khi chỉ nhập mã bộ đọc.
pub const VUNG_MAC_DINH: &str = "us";
/// Vùng có Document AI để tìm bộ đọc.
const CAC_VUNG: [&str; 2] = ["us", "eu"];
/// Chờ tối đa 1 yêu cầu (bản đồ A0 mất ~65 giây).
const CHO_TOI_DA: Duration = Duration::from_secs(180);
const THU_LAI_QUA_TAI: u32 = 3;
/// Cạnh dài tối đa khi phải gửi ảnh thay PDF (bằng A3 ở 300 DPI).
const CANH_ANH: u32 = 4961;
/// Chi phí / thời gian hiện ở Cấu hình (đo trên Mẫu TT05; giá theo bảng giá Enterprise Document OCR).
pub const CHI_PHI: &str = "≈ 1,5 USD / 1.000 trang OCR (số trang bằng số trang gửi Gemini), thêm ~8 giây mỗi trang A4";
/// Số trang tối đa mỗi yêu cầu `:process` đồng bộ của Enterprise Document OCR (giới hạn Google; chế độ không ảnh cho 30
/// trang nhưng chỉ khi các trang liền nhau từ trang 1 nên không dùng).
pub const TRANG_MOI_LAN: usize = 15;
/// Dung lượng PDF gửi kèm tối đa mỗi yêu cầu: giới hạn 40 MB, base64 làm dài thêm 1/3.
const TOI_DA_GUI: usize = 28 << 20;

/// Bộ đọc OCR của 1 mô hình Gemini service account.
#[derive(Debug, Clone, PartialEq)]
pub struct BoDocOcr {
    pub file_khoa: String,
    /// Như người dùng nhập: `projects/…/locations/us/processors/…`, `us/<mã>` hoặc chỉ `<mã>` (vùng `us`).
    pub bo_doc: String,
    /// Gốc API thay cho `https://{vùng}-documentai.googleapis.com/v1` (máy chủ giả trong test); trống = Google.
    pub(crate) goc: String,
    /// (token, project) dùng thẳng thay cho đọc file khoá (test).
    pub(crate) token_san: Option<(String, String)>,
}

/// 1 bộ đọc OCR có trên project.
#[derive(Debug, Clone, PartialEq)]
pub struct BoDocCo {
    pub ten_hien: String,
    pub vung: String,
    pub id: String,
    /// Đang bật (ENABLED).
    pub bat: bool,
}

impl BoDocCo {
    /// Giá trị ghi vào ô Bộ đọc OCR (không chứa mã project, đổi khoá cùng project vẫn dùng được).
    pub fn gia_tri(&self) -> String {
        format!("{}/{}", self.vung, self.id)
    }
}

/// (vùng, tên đầy đủ `projects/{project}/locations/{vùng}/processors/{mã}`) từ ô người dùng nhập.
pub fn ten_bo_doc(nhap: &str, du_an: &str) -> Result<(String, String), String> {
    let mut s = nhap.trim();
    if let Some(p) = s.find("projects/") {
        s = &s[p..];
    }
    s = s.trim_end_matches(":process").trim_matches('/');
    if s.is_empty() {
        return Err("Chưa nhập Bộ đọc OCR".into());
    }
    let hop_le = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let phan: Vec<&str> = s.split('/').collect();
    let (vung, id, du_an) = match phan.as_slice() {
        ["projects", p, "locations", v, "processors", id, ..] => (*v, *id, *p),
        [v, id] => (*v, *id, du_an),
        [id] => (VUNG_MAC_DINH, *id, du_an),
        _ => return Err(format!("Bộ đọc OCR \"{}\" sai dạng (cần <mã>, us/<mã> hoặc projects/…/locations/us/processors/<mã>)", nhap.trim())),
    };
    if !hop_le(vung) || !hop_le(id) || !hop_le(du_an) {
        return Err(format!("Bộ đọc OCR \"{}\" sai dạng", nhap.trim()));
    }
    Ok((vung.to_string(), format!("projects/{du_an}/locations/{vung}/processors/{id}")))
}

/// Lượt chạy OCR (giữ 1 chỗ trong giới hạn đồng thời; trả khi xong).
struct Luot;

static DANG_CHAY: Mutex<usize> = Mutex::new(0);
static CHO_LUOT: Condvar = Condvar::new();

impl Luot {
    /// Chờ tới lượt; `huy()` đúng trong lúc chờ → `None`.
    fn lay(huy: &dyn Fn() -> bool) -> Option<Self> {
        let mut n = DANG_CHAY.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if huy() {
                return None;
            }
            if *n < TOI_DA_DONG_THOI {
                *n += 1;
                return Some(Luot);
            }
            n = CHO_LUOT.wait_timeout(n, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

impl Drop for Luot {
    fn drop(&mut self) {
        let mut n = DANG_CHAY.lock().unwrap_or_else(|e| e.into_inner());
        *n = n.saturating_sub(1);
        CHO_LUOT.notify_one();
    }
}

/// Lỗi gọi Document AI → câu ngắn (ghi sau "Không đối chiếu được OCR: ").
fn loi_chu(e: LoiDoc) -> String {
    match e {
        LoiDoc::Mang(e) => format!("mất kết nối Document AI ({e})"),
        LoiDoc::Khoa(e) => format!("khoá không có quyền dùng bộ đọc OCR ({e})"),
        LoiDoc::QuaTai { .. } => "Document AI đang quá tải / vượt hạn mức".into(),
        LoiDoc::May(m, e) => format!("Document AI báo lỗi {m}: {e}"),
        LoiDoc::AnhKhongNhan(e) | LoiDoc::TraLoi(e) | LoiDoc::File(e) => e,
        LoiDoc::DaDung => "đã dừng".into(),
    }
}

impl BoDocOcr {
    pub fn moi(file_khoa: &str, bo_doc: &str) -> Self {
        Self { file_khoa: file_khoa.trim().into(), bo_doc: bo_doc.trim().into(), goc: String::new(), token_san: None }
    }

    /// (token OAuth, project) của file khoá service account.
    fn xac_thuc(&self) -> Result<(String, String), String> {
        if let Some(t) = &self.token_san {
            return Ok(t.clone());
        }
        if self.file_khoa.is_empty() {
            return Err("chưa chọn file khoá JSON (service account)".into());
        }
        super::sheet::token_sa(&self.file_khoa, super::mo_hinh::PHAM_VI_CLOUD)
    }

    fn goc(&self, vung: &str) -> String {
        if self.goc.is_empty() { format!("https://{vung}-documentai.googleapis.com/v1") } else { self.goc.trim_end_matches('/').to_string() }
    }

    /// Không theo chuyển hướng (redirect sang host khác sẽ mang theo token).
    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder().timeout_global(Some(CHO_TOI_DA)).http_status_as_error(false).max_redirects(0).build().into()
    }

    /// Bộ đọc OCR (loại OCR_PROCESSOR) có trên project của khoá, ở các vùng us / eu.
    pub fn liet_ke(&self) -> Result<Vec<BoDocCo>, String> {
        let (token, du_an) = self.xac_thuc()?;
        let mut ds = Vec::new();
        let mut loi = Vec::new();
        for vung in CAC_VUNG {
            let url = format!("{}/projects/{du_an}/locations/{vung}/processors", self.goc(vung));
            match super::mo_hinh::tra_loi(Self::agent().get(&url).header("Authorization", &format!("Bearer {token}")).call()) {
                Ok(v) => ds.extend(v["processors"].as_array().into_iter().flatten().filter(|p| p["type"] == "OCR_PROCESSOR").filter_map(|p| {
                    let id = p["name"].as_str()?.rsplit('/').next()?.to_string();
                    Some(BoDocCo { ten_hien: p["displayName"].as_str().unwrap_or(&id).to_string(), vung: vung.to_string(), id, bat: p["state"] == "ENABLED" })
                })),
                Err(e) => loi.push(loi_chu(e)),
            }
        }
        if ds.is_empty() && loi.len() == CAC_VUNG.len() {
            return Err(loi.swap_remove(0));
        }
        Ok(ds)
    }

    /// 1 yêu cầu `:process` cho các trang `trang` (đánh số trong tài liệu gửi) của tài liệu `tai_lieu` (`rawDocument` /
    /// `gcsDocument`); `trang_goc`: các trang đó trong file PDF gốc. 429 / 503 chờ rồi thử lại (thôi khi `huy()`).
    fn process(&self, tai_lieu: (&str, Value), trang: &[usize], trang_goc: &[usize], huy: &dyn Fn() -> bool) -> Result<VanBanOcr, String> {
        let (token, du_an) = self.xac_thuc()?;
        let (vung, ten) = ten_bo_doc(&self.bo_doc, &du_an)?;
        let mut than = json!({
            "skipHumanReview": true,
            // Chỉ lấy phần cần dùng: bỏ ảnh trang (vài trăm KB) và các khối / đoạn / dòng
            "fieldMask": "text,pages.pageNumber,pages.dimension,pages.transforms,pages.tokens,pages.symbols",
            "processOptions": {
                "ocrConfig": { "enableSymbol": true, "hints": { "languageHints": ["vi"] } },
                "individualPageSelector": { "pages": trang }
            }
        });
        than[tai_lieu.0] = tai_lieu.1;
        let url = format!("{}/{ten}:process", self.goc(&vung));
        let than = than.to_string();
        let mut lan = 0;
        loop {
            let kq = super::mo_hinh::tra_loi(Self::agent().post(&url).header("Content-Type", "application/json").header("Authorization", &format!("Bearer {token}")).send(&than));
            match kq {
                Err(LoiDoc::QuaTai { cho }) if lan < THU_LAI_QUA_TAI => {
                    let het = std::time::Instant::now() + cho.unwrap_or(Duration::from_secs(2 << lan));
                    lan += 1;
                    while std::time::Instant::now() < het {
                        if huy() {
                            return Err("đã dừng".into());
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
                kq => return VanBanOcr::tu_phan_hoi(&kq.map_err(loi_chu)?, trang_goc),
            }
        }
    }

    /// OCR các trang của `pdf` (đường dẫn máy hoặc URL) mà mô hình đọc đã / sẽ đọc: `chon_trang(bản trên máy, số trang)`
    /// (cùng hàm chọn trang với mô hình). `huy()` đúng (mô hình đọc đã lỗi, không cần đối chiếu) → thôi trước khi gửi.
    pub fn ocr_file(&self, pdf: &Path, chon_trang: &dyn Fn(&Path, usize) -> Result<Vec<usize>, String>, huy: &dyn Fn() -> bool) -> Result<VanBanOcr, String> {
        let _luot = Luot::lay(huy).ok_or("đã dừng")?;
        let url = super::chay::la_url(pdf);
        let tam = url.map(super::chay::TepTam::tai).transpose()?;
        let ban_may = tam.as_ref().map_or(pdf, |t| t.0.as_path());
        let so_trang = mupdf::pdf::PdfDocument::open(ban_may.to_string_lossy().as_ref()).and_then(|d| d.page_count()).map_err(|e| format!("không mở được PDF: {e}"))? as usize;
        if so_trang == 0 {
            return Err("PDF không có trang nào".into());
        }
        let trang = chon_trang(ban_may, so_trang)?;
        let gcs = std::cell::Cell::new(url.filter(|u| u.starts_with("https://storage.googleapis.com/")));
        let mut ds = Vec::new();
        for khoi in khoi_trang(&trang) {
            if huy() {
                return Err("đã dừng".into());
            }
            ds.push(self.ocr_khoi(ban_may, &gcs, so_trang, khoi, huy)?);
        }
        Ok(VanBanOcr::ghep(ds))
    }

    /// OCR 1 khối trang (≤ `TRANG_MOI_LAN`, số trang gốc) trong 1 yêu cầu. Cloud Storage: đường dẫn `gs://` kèm chọn trang
    /// (lỗi → thôi dùng `gs://` cho file này). Máy: PDF chỉ gồm các trang của khối; quá lớn → chia đôi khối; 1 trang vẫn
    /// quá → ảnh JPEG của trang (ảnh theo trang như hiển thị, cùng khung toạ độ).
    fn ocr_khoi(&self, ban_may: &Path, gcs: &std::cell::Cell<Option<&str>>, so_trang: usize, khoi: &[usize], huy: &dyn Fn() -> bool) -> Result<VanBanOcr, String> {
        if let Some(url) = gcs.get() {
            match self.process(("gcsDocument", json!({ "gcsUri": super::mo_hinh::uri_gcs(url), "mimeType": "application/pdf" })), khoi, khoi, huy) {
                Ok(v) => return Ok(v),
                Err(_) => gcs.set(None),
            }
        }
        let thu_tu: Vec<usize> = (1..=khoi.len()).collect();
        if let Some(b) = super::chay::pdf_cac_trang_toi_da(ban_may, khoi, so_trang, TOI_DA_GUI) {
            return self.process(("rawDocument", json!({ "content": super::anh::base64(&b), "mimeType": "application/pdf" })), &thu_tu, khoi, huy);
        }
        if khoi.len() > 1 {
            let (a, b) = khoi.split_at(khoi.len() / 2);
            return Ok(VanBanOcr::ghep(vec![self.ocr_khoi(ban_may, gcs, so_trang, a, huy)?, self.ocr_khoi(ban_may, gcs, so_trang, b, huy)?]));
        }
        let doc = mupdf::pdf::PdfDocument::open(ban_may.to_string_lossy().as_ref()).map_err(|e| format!("không mở được PDF: {e}"))?;
        let anh = super::anh::CauHinhAnh { dpi: 200.0, canh_toi_da: CANH_ANH, chat_luong: 85, ..Default::default() };
        let jpeg = super::anh::jpeg_trang(&doc, khoi[0], &anh)?;
        self.process(("rawDocument", json!({ "content": super::anh::base64(&jpeg), "mimeType": "image/jpeg" })), &[1], khoi, huy)
    }
}

/// Chia các trang cần OCR thành khối ≤ `TRANG_MOI_LAN` trang (giữ thứ tự).
pub fn khoi_trang(trang: &[usize]) -> Vec<&[usize]> {
    trang.chunks(TRANG_MOI_LAN).collect()
}

#[cfg(test)]
mod tests {
    use super::super::mo_hinh::tests::may_chu_gia;
    use super::*;

    fn gia(goc: &str, bo_doc: &str) -> BoDocOcr {
        BoDocOcr { goc: goc.into(), token_san: Some(("tk".into(), "du-an".into())), ..BoDocOcr::moi("", bo_doc) }
    }

    #[test]
    fn ten_bo_doc_nhieu_dang_nhap() {
        assert_eq!(ten_bo_doc("abc123", "p").unwrap(), ("us".into(), "projects/p/locations/us/processors/abc123".into()));
        assert_eq!(ten_bo_doc(" eu/abc ", "p").unwrap(), ("eu".into(), "projects/p/locations/eu/processors/abc".into()));
        assert_eq!(ten_bo_doc("projects/q/locations/us/processors/x1", "p").unwrap().1, "projects/q/locations/us/processors/x1", "tên đầy đủ giữ project đã ghi");
        assert_eq!(ten_bo_doc("https://us-documentai.googleapis.com/v1/projects/q/locations/us/processors/x1:process", "p").unwrap().1, "projects/q/locations/us/processors/x1");
        assert!(ten_bo_doc("", "p").is_err());
        assert!(ten_bo_doc("a/b/c", "p").is_err());
        assert!(ten_bo_doc("us/a b", "p").is_err());
    }

    #[test]
    fn liet_ke_chi_lay_bo_doc_ocr() {
        let us = json!({ "processors": [
            { "name": "projects/du-an/locations/us/processors/111", "type": "OCR_PROCESSOR", "displayName": "sohoa-ocr", "state": "ENABLED" },
            { "name": "projects/du-an/locations/us/processors/222", "type": "FORM_PARSER_PROCESSOR", "displayName": "form", "state": "ENABLED" }
        ] });
        let eu = json!({ "processors": [{ "name": "projects/du-an/locations/eu/processors/333", "type": "OCR_PROCESSOR", "displayName": "cu", "state": "DISABLED" }] });
        let (dia_chi, nhan) = may_chu_gia(vec![(200, vec![], us.to_string()), (200, vec![], eu.to_string())]);
        let ds = gia(&dia_chi, "").liet_ke().unwrap();
        assert_eq!(ds, vec![BoDocCo { ten_hien: "sohoa-ocr".into(), vung: "us".into(), id: "111".into(), bat: true }, BoDocCo { ten_hien: "cu".into(), vung: "eu".into(), id: "333".into(), bat: false }]);
        assert_eq!(ds[0].gia_tri(), "us/111");
        let yc = nhan.recv().unwrap();
        assert!(yc.starts_with("GET /v1/projects/du-an/locations/us/processors "), "{yc}");
        assert!(yc.to_lowercase().contains("authorization: bearer tk"));
        // Cả 2 vùng lỗi → báo lỗi
        let (dia_chi, _n) = may_chu_gia(vec![(403, vec![], r#"{"error":{"message":"API disabled"}}"#.into()), (403, vec![], r#"{"error":{"message":"API disabled"}}"#.into())]);
        assert!(gia(&dia_chi, "").liet_ke().unwrap_err().contains("API disabled"));
    }

    /// Phản hồi giả `n` trang: trang k có chữ "Tk" (1 chữ, 1 khung).
    fn phan_hoi(n: usize) -> String {
        let text: String = (1..=n).map(|k| format!("T{k}\n")).collect();
        let mut vt = 0;
        let pages: Vec<Value> = (1..=n)
            .map(|k| {
                let dai = format!("T{k}").chars().count();
                let p = json!({ "pageNumber": k, "tokens": [{ "layout": { "textAnchor": { "textSegments": [{ "startIndex": vt.to_string(), "endIndex": (vt + dai).to_string() }] }, "confidence": 0.9,
                    "boundingPoly": { "normalizedVertices": [{ "x": 0.1, "y": 0.1 }, { "x": 0.2, "y": 0.1 }, { "x": 0.2, "y": 0.12 }, { "x": 0.1, "y": 0.12 }] } } }], "symbols": [] });
                vt += dai + 1;
                p
            })
            .collect();
        json!({ "document": { "text": text, "pages": pages } }).to_string()
    }

    fn than_yc(yc: &str) -> Value {
        serde_json::from_str(&yc[yc.find("\r\n\r\n").unwrap() + 4..]).unwrap()
    }

    #[test]
    fn ocr_dung_cac_trang_da_chon_kem_chon_trang_va_bat_ky_tu() {
        let d = std::env::temp_dir().join(format!("dema4_ocr_dai_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pdf = d.join("a.pdf");
        crate::chung::thu_nghiem::tao_pdf(&pdf, 3);
        let (dia_chi, nhan) = may_chu_gia(vec![(429, vec![("Retry-After", "0")], "{}".into()), (200, vec![], phan_hoi(2))]);
        let chon = |_: &Path, n: usize| -> Result<Vec<usize>, String> {
            assert_eq!(n, 3);
            Ok(vec![2, 3])
        };
        let v = gia(&dia_chi, "us/111").ocr_file(&pdf, &chon, &|| false).unwrap();
        assert_eq!(v.chu.iter().collect::<String>(), "T1\nT2\n");
        assert_eq!(v.trang_tok, vec![2, 3], "trang thứ k của PDF gửi → trang gốc");
        let _ = nhan.recv().unwrap();
        let yc = nhan.recv().unwrap();
        assert!(yc.starts_with("POST /v1/projects/du-an/locations/us/processors/111:process "), "{yc}");
        let than = than_yc(&yc);
        assert_eq!(than["processOptions"]["individualPageSelector"]["pages"], json!([1, 2]));
        assert_eq!(than["processOptions"]["ocrConfig"]["enableSymbol"], true);
        assert_eq!(than["rawDocument"]["mimeType"], "application/pdf");
        assert!(than["fieldMask"].as_str().unwrap().contains("pages.tokens"));
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD.decode(than["rawDocument"]["content"].as_str().unwrap()).unwrap();
        assert_eq!(lopdf::Document::load_mem(&b).unwrap().get_pages().len(), 2, "gửi đúng các trang đã chọn");
        // Lỗi máy chủ → chuỗi lỗi, không hoảng
        let (dia_chi, _n) = may_chu_gia(vec![(500, vec![], r#"{"error":{"message":"Internal"}}"#.into())]);
        assert_eq!(gia(&dia_chi, "us/111").ocr_file(&pdf, &|_, _| Ok(vec![1]), &|| false).unwrap_err(), "Document AI báo lỗi 500: Internal");
        // Đã huỷ trước khi gửi → không gọi
        assert_eq!(gia("http://127.0.0.1:9", "us/111").ocr_file(&pdf, &|_, _| Ok(vec![1]), &|| true).unwrap_err(), "đã dừng");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nhieu_trang_chia_khoi_15_roi_ghep_giu_so_trang() {
        assert_eq!(khoi_trang(&(1..=31).collect::<Vec<_>>()).iter().map(|k| k.len()).collect::<Vec<_>>(), [15, 15, 1]);
        assert!(khoi_trang(&[]).is_empty());
        let d = std::env::temp_dir().join(format!("dema4_ocr_khoi_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pdf = d.join("b.pdf");
        crate::chung::thu_nghiem::tao_pdf(&pdf, 20);
        let (dia_chi, nhan) = may_chu_gia(vec![(200, vec![], phan_hoi(15)), (200, vec![], phan_hoi(5))]);
        let v = gia(&dia_chi, "us/111").ocr_file(&pdf, &|_, n| Ok((1..=n).collect()), &|| false).unwrap();
        assert_eq!(v.trang_tok, (1..=20).map(|t| t as u32).collect::<Vec<_>>(), "ghép 2 khối giữ đúng số trang gốc");
        assert_eq!(v.cac_trang().len(), 20);
        // Chữ khối sau dời vị trí đúng: chữ thứ 16 là "T1" của khối 2 (trang 16)
        let (a, b, _) = v.tok[15];
        assert_eq!(v.chu[a..b].iter().collect::<String>(), "T1");
        let k1 = than_yc(&nhan.recv().unwrap());
        let k2 = than_yc(&nhan.recv().unwrap());
        assert_eq!(k1["processOptions"]["individualPageSelector"]["pages"].as_array().unwrap().len(), 15);
        assert_eq!(k2["processOptions"]["individualPageSelector"]["pages"], json!([1, 2, 3, 4, 5]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Gọi thật Document AI: `DEMA4_OCR_KHOA` (đường dẫn file khoá service account), `DEMA4_OCR_BO_DOC` (vd `us/<mã>`),
    /// `DEMA4_OCR_PDF` (đường dẫn máy hoặc URL, nhiều file cách nhau `|`), `DEMA4_OCR_TRANG` (chọn trang, trống = trang 1). In văn bản OCR rút gọn, không in khoá / project.
    #[test]
    #[ignore]
    fn ocr_that() {
        let bien = |k: &str| std::env::var(k).unwrap_or_default();
        let mut bo = BoDocOcr::moi(&bien("DEMA4_OCR_KHOA"), &bien("DEMA4_OCR_BO_DOC"));
        if bo.bo_doc.is_empty() {
            let ds = bo.liet_ke().unwrap();
            println!("bộ đọc OCR: {:?}", ds.iter().map(|b| (&b.ten_hien, b.gia_tri(), b.bat)).collect::<Vec<_>>());
            bo.bo_doc = ds.iter().find(|b| b.ten_hien == "sohoa-sm-ocr-thu" && b.bat).expect("không thấy bộ đọc sohoa-sm-ocr-thu").gia_tri();
        }
        for f in bien("DEMA4_OCR_PDF").split('|').filter(|f| !f.is_empty()) {
            let t = std::time::Instant::now();
            // `DEMA4_OCR_TRANG`: chuỗi chọn trang như ô Trang (trống = trang 1), mỗi trang tính phí 1 trang
            let chon = bien("DEMA4_OCR_TRANG");
            let chon = if chon.is_empty() { "1".to_string() } else { chon };
            match bo.ocr_file(Path::new(f), &|_, n| Ok(crate::chuc_nang::tach_van_ban::core::cat_nang_cao::trang_theo_chuoi(&chon, n)), &|| false) {
                Ok(v) => println!("✓ {:.1} s · trang {:?} · {} ký tự · {} chữ ({} có khung) · {} ký tự có độ chắc · khung đầu {:?}\n{}", t.elapsed().as_secs_f32(), v.cac_trang(), v.chu.len(), v.tok.len(), v.hop.iter().flatten().count(), v.sym.len(), v.hop.iter().flatten().take(3).collect::<Vec<_>>(), v.chu.iter().take(300).collect::<String>()),
                Err(e) => println!("✗ {e}"),
            }
        }
    }
}
