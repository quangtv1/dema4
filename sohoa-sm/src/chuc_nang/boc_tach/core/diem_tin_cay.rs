//! Điểm tin cậy từng ô (0–100): giúp người kiểm tra ưu tiên soát ô điểm thấp và chọn dòng đọc lại bằng mô hình Pro.
//! Đây là "ưu tiên kiểm", không phải "bỏ qua được": ô điểm cao vẫn có thể sai.
//!
//! - Gemini (generateContent) trả kèm logprobs: ghép token vào giá trị từng trường theo vị trí ký tự (tính cả dấu `"`
//!   đóng — quyết định "dừng ở đây"); điểm = round(padj × 100), padj = xác suất token thấp nhất của ô, tại mỗi vị trí
//!   cộng thêm các phương án chỉ khác hoa/thường, khoảng trắng hoặc dấu chấm cuối (bước chuẩn hoá sẽ gộp chúng).
//!   Ô trống: xác suất token chứa cặp `""`.
//! - Quy tắc (không gọi thêm): ngày, số, ký hiệu, giá trị thuộc danh sách. Vi phạm → điểm tối đa `TRAN_QUY_TAC`, kèm lý do.
//! - Đối chiếu OCR (Document AI, tuỳ chọn của mô hình Gemini service account): `doi_chieu_ocr` chấm từng ô theo văn bản
//!   OCR trang đầu, rồi gộp vào đây bằng `gop_ocr` (điểm ô = min các nguồn).
//! - Mô hình không có logprobs và không bật OCR: chỉ quy tắc; ô qua quy tắc không có điểm (không tô).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::doc_json;
use super::loai_tai_lieu::{ChuanHoa, LoaiTaiLieu};

/// Mốc thang màu (tạm, đo trên 16 file Mẫu TT05 — sửa ở đây). Ô ≥ `MOC_TRANG` không tô.
pub const MOC_TRANG: u8 = 98;
/// Ô 90–97: vàng nhạt.
pub const MOC_VANG_NHAT: u8 = 90;
/// Ô 80–89: vàng; dưới mốc này: cam.
pub const MOC_VANG: u8 = 80;
/// Dòng có độ tin cậy (điểm ô thấp nhất) ≥ mốc này — tức không có ô cam — có Trạng thái "OK"; dưới: "Cần kiểm".
pub const MOC_OK: u8 = MOC_VANG;
/// Ô vi phạm quy tắc: điểm không quá mức này (luôn rơi vào bậc cam).
pub const TRAN_QUY_TAC: u8 = 79;
/// Số phương án mỗi vị trí xin kèm logprobs (Gemini cần cả `responseLogprobs` và `logprobs`).
pub const SO_PHUONG_AN: u32 = 5;

/// Điểm 1 ô và lý do (token không chắc / quy tắc bị vi phạm).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiemO {
    pub diem: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ly_do: String,
}

impl DiemO {
    /// Ghi chú ô (Excel / Google Sheet, rê chuột trong app): "Độ tin cậy 41% — chữ '7' không chắc".
    pub fn ghi_chu(&self) -> String {
        if self.ly_do.is_empty() { format!("Độ tin cậy {}%", self.diem) } else { format!("Độ tin cậy {}% — {}", self.diem, self.ly_do) }
    }
}

/// 4 bậc màu của ô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bac {
    Trang,
    VangNhat,
    Vang,
    Cam,
}

impl Bac {
    pub const TAT_CA: [Bac; 4] = [Bac::Trang, Bac::VangNhat, Bac::Vang, Bac::Cam];

    /// Không có điểm (dữ liệu cũ, ô sửa tay, mô hình không có logprobs và qua quy tắc) = trắng.
    pub fn cua(diem: Option<u8>) -> Bac {
        match diem {
            None => Bac::Trang,
            Some(d) if d >= MOC_TRANG => Bac::Trang,
            Some(d) if d >= MOC_VANG_NHAT => Bac::VangNhat,
            Some(d) if d >= MOC_VANG => Bac::Vang,
            Some(_) => Bac::Cam,
        }
    }

    /// Màu nền 0xRRGGBB (màu đặc để lọc theo màu được); trắng = không tô.
    pub fn mau(self) -> Option<u32> {
        match self {
            Bac::Trang => None,
            Bac::VangNhat => Some(0xFFF8D9),
            Bac::Vang => Some(0xFFE680),
            Bac::Cam => Some(0xFFB45C),
        }
    }

    pub fn ten(self) -> &'static str {
        match self {
            Bac::Trang => "Trắng",
            Bac::VangNhat => "Vàng nhạt",
            Bac::Vang => "Vàng",
            Bac::Cam => "Cam",
        }
    }

    /// Khoảng điểm của bậc (dòng giải thích ở tab Thang màu).
    pub fn khoang(self) -> String {
        match self {
            Bac::Trang => format!("≥ {MOC_TRANG}"),
            Bac::VangNhat => format!("{MOC_VANG_NHAT}–{}", MOC_TRANG - 1),
            Bac::Vang => format!("{MOC_VANG}–{}", MOC_VANG_NHAT - 1),
            Bac::Cam => format!("< {MOC_VANG} hoặc vi phạm quy tắc"),
        }
    }

    pub fn y_nghia(self) -> &'static str {
        match self {
            Bac::Trang => "Các nguồn điểm không thấy vấn đề. Màu trắng không có nghĩa chắc chắn đúng — vẫn cần kiểm tra mẫu.",
            Bac::VangNhat => "Khớp nhưng kém chắc (OCR hoặc mô hình) — xem lướt.",
            Bac::Vang => "Không chắc — nên kiểm.",
            Bac::Cam => "OCR đọc khác / không thấy, ký tự không chắc, hoặc sai quy tắc (ngày, số, ký hiệu, danh sách) — kiểm trước.",
        }
    }
}

/// Mô hình không trả xác suất chữ (logprobs): điểm chỉ dựa trên quy tắc.
pub const LY_DO_CHI_QUY_TAC: &str = "Mô hình này không trả xác suất chữ, điểm chỉ dựa trên quy tắc";

/// Tên tab giải thích thang màu trong Excel / Google Sheet.
pub const TAB_THANG_MAU: &str = "Thang màu";

/// Bảng tab "Thang màu" (dòng đầu là tiêu đề).
pub fn bang_thang_mau() -> Vec<Vec<String>> {
    let mut b = vec![vec!["Màu".to_string(), "Điểm ô".into(), "Ý nghĩa".into()]];
    b.extend(Bac::TAT_CA.iter().map(|m| vec![m.ten().to_string(), m.khoang(), m.y_nghia().to_string()]));
    b.push(vec![]);
    b.push(vec!["Ghi chú".into(), String::new(), "Màu trắng không có nghĩa chắc chắn đúng. Điểm chỉ giúp ưu tiên ô cần kiểm; rê chuột / mở ghi chú của ô để xem điểm và lý do.".into()]);
    b.push(vec![String::new(), String::new(), format!("Cột \"Độ tin cậy\" = điểm ô thấp nhất trong dòng; dòng có ô cam (dưới {MOC_OK}) có Trạng thái \"Cần kiểm\". Mốc thang màu là mốc tạm.")]);
    b.push(vec!["Nguồn điểm".into(), String::new(), "Điểm ô = điểm thấp nhất của các nguồn: đối chiếu OCR (Document AI, nếu bật), xác suất chữ của mô hình (nếu có), quy tắc (ngày, số, ký hiệu, danh sách).".into()]);
    b.push(vec![String::new(), String::new(), "Đối chiếu OCR: Số, Ký hiệu, Ngày khớp chặt từng ký tự (ký tự OCR không chắc thì hạ điểm); Cơ quan, Trích yếu, Địa chỉ khớp theo độ phủ. Ô trống và trường lấy ở trang cuối không đối chiếu.".into()]);
    b.push(vec![String::new(), String::new(), format!("Điểm theo xác suất chữ chỉ có khi đọc bằng mô hình trả xác suất (hiện chỉ gemini-2.5-flash). Không bật OCR và {}: ô qua quy tắc không tô, ô sai quy tắc tô cam.", LY_DO_CHI_QUY_TAC.to_lowercase())]);
    b
}

/// Độ tin cậy dòng = điểm ô thấp nhất; không ô nào có điểm → `None`.
pub fn diem_dong<'a>(diem: impl IntoIterator<Item = &'a DiemO>) -> Option<u8> {
    diem.into_iter().map(|d| d.diem).min()
}

/// Trạng thái dòng: lỗi → "Lỗi"; độ tin cậy dưới `MOC_OK` → "Cần kiểm"; còn lại "OK".
pub fn trang_thai(loi: bool, do_tin_cay: Option<u8>) -> &'static str {
    use super::tron_sheet::{TT_CAN_KIEM, TT_LOI, TT_OK};
    if loi {
        TT_LOI
    } else if do_tin_cay.is_some_and(|d| d < MOC_OK) {
        TT_CAN_KIEM
    } else {
        TT_OK
    }
}

// ----- logprobs -----

/// 1 token của câu trả lời: chữ, logprob, các phương án top-N (chữ, logprob).
#[derive(Debug, Clone, PartialEq)]
pub struct TokenLp {
    pub token: String,
    pub lp: f64,
    pub top: Vec<(String, f64)>,
}

/// Logprobs của phản hồi `generateContent` (`candidates[0].logprobsResult`); không có → `None`.
pub fn doc_logprobs(v: &Value) -> Option<Vec<TokenLp>> {
    let r = &v["candidates"][0]["logprobsResult"];
    let chon = r["chosenCandidates"].as_array().filter(|a| !a.is_empty())?;
    let top = r["topCandidates"].as_array();
    Some(
        chon.iter()
            .enumerate()
            .map(|(i, c)| TokenLp {
                token: c["token"].as_str().unwrap_or_default().to_string(),
                lp: c["logProbability"].as_f64().unwrap_or(0.0),
                top: top
                    .and_then(|t| t.get(i))
                    .and_then(|t| t["candidates"].as_array())
                    .map(|a| a.iter().map(|x| (x["token"].as_str().unwrap_or_default().to_string(), x["logProbability"].as_f64().unwrap_or(0.0))).collect())
                    .unwrap_or_default(),
            })
            .collect(),
    )
}

/// Khoảng byte của giá trị trường `bien` trong `json` (để ghép token): chuỗi → (đầu nội dung, sau dấu `"` đóng), ô trống →
/// cả cặp `""`; `null` / số → chính chữ đó. Lấy lần xuất hiện đầu tiên của khoá. Không thấy → `None`.
fn khoang_gia_tri(json: &str, bien: &str) -> Option<(usize, usize)> {
    let khoa = format!("\"{bien}\"");
    let b = json.as_bytes();
    let mut tu = 0;
    while let Some(p) = json[tu..].find(&khoa).map(|p| p + tu) {
        tu = p + khoa.len();
        if p > 0 && b[p - 1] == b'\\' {
            continue;
        }
        let mut i = tu;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b':' {
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        if b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            if j >= b.len() {
                return None;
            }
            // Có nội dung: từ chữ đầu tới hết dấu " đóng; trống: cả cặp ""
            return Some(if j > i + 1 { (i + 1, j + 1) } else { (i, j + 1) });
        }
        let het = json[i..].find([',', '}', ']', '\n']).map_or(json.len(), |k| i + k);
        let lit = json[i..het].trim_end();
        return (!lit.is_empty()).then(|| (i, i + lit.len()));
    }
    None
}

/// Khoá so sánh phương án: bỏ khoảng trắng hai đầu, chữ thường, bỏ dấu chấm hai đầu.
fn khoa_pa(t: &str) -> String {
    t.trim().to_lowercase().trim_matches('.').to_string()
}

/// Xác suất hiệu dụng của token: xác suất token đã chọn cộng các phương án top-N chỉ khác hoa/thường, khoảng trắng,
/// dấu chấm cuối.
fn p_hieu_dung(t: &TokenLp) -> f64 {
    let k = khoa_pa(&t.token);
    let cong: f64 = t.top.iter().filter(|(a, _)| *a == t.token || khoa_pa(a) == k).map(|(_, lp)| lp.exp()).sum();
    cong.max(t.lp.exp()).min(1.0)
}

/// Điểm logprobs của 1 ô: (padj, chỉ số token thấp nhất).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiemLp {
    pub padj: f64,
    pub i_thap: usize,
}

/// Ghép token vào giá trị từng trường `bien` theo vị trí byte; nối các token phải trùng khít `tra_loi`, không thì `None`
/// (phản hồi có phần không kèm logprobs). Trường không có trong câu trả lời → `None` ở vị trí đó.
pub fn ghep_truong(tra_loi: &str, tok: &[TokenLp], bien: &[&str]) -> Option<Vec<Option<DiemLp>>> {
    if tok.is_empty() || tok.iter().map(|t| t.token.as_str()).collect::<String>() != tra_loi {
        return None;
    }
    let mut vt = Vec::with_capacity(tok.len());
    let mut p = 0;
    for t in tok {
        vt.push((p, p + t.token.len()));
        p += t.token.len();
    }
    Some(
        bien.iter()
            .map(|b| {
                let (a, z) = khoang_gia_tri(tra_loi, b)?;
                let mut best: Option<DiemLp> = None;
                for (i, (x, y)) in vt.iter().enumerate() {
                    if *x < z && *y > a {
                        let pe = p_hieu_dung(&tok[i]);
                        if best.is_none_or(|d| pe < d.padj) {
                            best = Some(DiemLp { padj: pe, i_thap: i });
                        }
                    }
                }
                best
            })
            .collect(),
    )
}

/// Lý do cho ô điểm thấp: token yếu nhất và phương án kế tiếp ("chữ '7' không chắc (có thể là 'a')").
fn ly_do_lp(tok: &[TokenLp], d: DiemLp, o_trong: bool) -> String {
    let t = &tok[d.i_thap];
    let sach = |s: &str| s.trim().trim_matches(['"', ',', ':', '{', '}']).trim().to_string();
    let chu = sach(&t.token);
    let khac = t.top.iter().filter(|(a, _)| khoa_pa(a) != khoa_pa(&t.token)).map(|(a, _)| sach(a)).find(|a| !a.is_empty());
    let them = khac.map_or_else(String::new, |a| format!(" (có thể là '{a}')"));
    if o_trong {
        format!("không chắc ô này để trống{them}")
    } else if chu.is_empty() {
        "không chắc đã đọc hết nội dung".into()
    } else {
        format!("chữ '{chu}' không chắc{them}")
    }
}

// ----- quy tắc -----

const MA_LOAI: [(&str, &str); 9] = [("QĐ", "Quyết định"), ("HĐ", "Hợp đồng"), ("TB", "Thông báo"), ("BC", "Báo cáo"), ("TTr", "Tờ trình"), ("CV", "Công văn"), ("KH", "Kế hoạch"), ("NQ", "Nghị quyết"), ("KL", "Kết luận")];

fn la_ky_tu_ma(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == 'Đ' || c == 'đ'
}

/// Các đoạn ngăn bởi `-` `/` `.` đều khác rỗng và chỉ gồm chữ / số (kể cả Đ).
fn dung_doan(s: &str) -> bool {
    !s.is_empty() && s.split(['-', '/', '.']).all(|d| !d.is_empty() && d.chars().all(la_ky_tu_ma))
}

/// Có "QD" / "HD" đứng riêng (không liền chữ in hoa khác) — thiếu chữ Đ.
fn thieu_d(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let hoa = |x: Option<&char>| x.is_some_and(|x| x.is_ascii_uppercase() || *x == 'Đ');
    (0..c.len().saturating_sub(1)).any(|i| matches!((c[i], c[i + 1]), ('Q', 'D') | ('H', 'D')) && !hoa(i.checked_sub(1).and_then(|j| c.get(j))) && !hoa(c.get(i + 2)))
}

fn nam_hien_tai() -> i32 {
    use chrono::Datelike;
    chrono::Local::now().year()
}

/// Lỗi ngày (giá trị đã chuẩn hoá). `co_ky_hieu`: văn bản có ký hiệu (văn bản hành chính có ký hiệu luôn ghi đủ ngày).
fn loi_ngay(v: &str, co_ky_hieu: bool, kiem_trong: bool) -> Option<String> {
    let v = v.trim();
    if v.is_empty() {
        return (kiem_trong && co_ky_hieu).then(|| "văn bản có ký hiệu mà trống ngày".into());
    }
    let so: Vec<&str> = v.split('/').collect();
    let la_so = |s: &str, n: usize| s.len() == n && s.chars().all(|c| c.is_ascii_digit());
    match so.as_slice() {
        [d, m, y] if la_so(d, 2) && la_so(m, 2) && la_so(y, 4) => {
            let (d, m, y) = (d.parse::<u32>().ok()?, m.parse::<u32>().ok()?, y.parse::<i32>().ok()?);
            if chrono::NaiveDate::from_ymd_opt(y, m, d).is_none() {
                Some("ngày không có thật".into())
            } else if !(1900..=nam_hien_tai()).contains(&y) {
                Some("năm ngoài khoảng hợp lý".into())
            } else {
                None
            }
        }
        [m, y] if la_so(m, 2) && la_so(y, 4) && (1..=12).contains(&m.parse::<u32>().unwrap_or(0)) => co_ky_hieu.then(|| "văn bản có ký hiệu mà ngày thiếu ngày/tháng".into()),
        [y] if la_so(y, 4) => co_ky_hieu.then(|| "văn bản có ký hiệu mà ngày thiếu ngày/tháng".into()),
        _ => Some("ngày sai dạng dd/mm/yyyy".into()),
    }
}

/// Lý do vi phạm quy tắc của từng trường (cùng thứ tự `loai.truong`). `tho`: giá trị mô hình trả trước chuẩn hoá (biết ô
/// Danh sách bị để trống vì không khớp).
pub fn quy_tac(loai: &LoaiTaiLieu, gia_tri: &[String], tho: &[String]) -> Vec<Option<String>> {
    let lay = |bien: &str| loai.truong.iter().position(|t| t.bien == bien).and_then(|i| gia_tri.get(i)).map(|s| s.trim()).unwrap_or("");
    let ky_hieu = lay("ky_hieu");
    let so_ky_hieu = lay("so_ky_hieu");
    let co_ky_hieu = !ky_hieu.is_empty() || so_ky_hieu.chars().any(char::is_alphabetic);
    let gia_tri_loai = loai.truong.iter().position(|t| t.chuan_hoa == ChuanHoa::DanhSach && t.bien.starts_with("loai")).and_then(|i| gia_tri.get(i)).map(|s| s.trim()).unwrap_or("");
    let ngay_dau = loai.truong.iter().position(|t| t.chuan_hoa == ChuanHoa::Ngay);
    loai.truong
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let v = gia_tri.get(i).map_or("", |s| s.trim());
            let raw = tho.get(i).map_or("", |s| s.trim());
            if t.chuan_hoa == ChuanHoa::Ngay {
                return loi_ngay(v, co_ky_hieu, ngay_dau == Some(i));
            }
            if t.chuan_hoa == ChuanHoa::DanhSach && v.is_empty() {
                if !raw.is_empty() {
                    return Some("giá trị không thuộc danh sách".into());
                }
                return t.bat_buoc.then(|| "trống (trường bắt buộc, chọn trong danh sách)".into());
            }
            if t.bien == "so" && !v.is_empty() {
                if !dung_doan(v) {
                    return Some("số có ký tự lạ".into());
                }
                if !v.chars().any(|c| c.is_ascii_digit()) {
                    return Some("số không có chữ số".into());
                }
            }
            if t.bien == "ky_hieu" && !v.is_empty() {
                let than = v.strip_prefix(['/', '-']);
                if !than.is_some_and(dung_doan) {
                    return Some("ký hiệu sai mẫu (vd /QĐ-UBND, -TB/BCSĐ)".into());
                }
                if let Some(dau) = than.and_then(|s| s.split(['-', '/']).next()) {
                    if let Some((_, ten)) = MA_LOAI.iter().find(|(m, _)| *m == dau) {
                        if !gia_tri_loai.is_empty() && !gia_tri_loai.contains(ten) {
                            return Some(format!("mã {dau} trong ký hiệu không khớp loại \"{gia_tri_loai}\""));
                        }
                    }
                }
            }
            if t.bien.contains("ky_hieu") && thieu_d(v) {
                return Some("ký hiệu viết QD/HD, thiếu chữ Đ".into());
            }
            None
        })
        .collect()
}

/// Điểm từng ô (cùng thứ tự `loai.truong`): logprobs (nếu có) + quy tắc. `tra_loi`: câu trả lời thô của mô hình;
/// `tok`: logprobs của đúng câu trả lời đó.
pub fn cham(loai: &LoaiTaiLieu, tra_loi: &str, tok: Option<&[TokenLp]>, gia_tri: &[String]) -> Vec<Option<DiemO>> {
    let bien: Vec<&str> = loai.truong.iter().map(|t| t.bien.as_str()).collect();
    let tho: Vec<String> = match doc_json::doc_khop(tra_loi, &bien) {
        Some(m) => bien.iter().map(|b| doc_json::chuoi(&m, b)).collect(),
        None => vec![String::new(); bien.len()],
    };
    let lp = tok.and_then(|t| ghep_truong(tra_loi, t, &bien).map(|d| (t, d)));
    quy_tac(loai, gia_tri, &tho)
        .into_iter()
        .enumerate()
        .map(|(i, qt)| {
            let lp_o = lp.as_ref().and_then(|(t, d)| d[i].map(|x| (*t, x)));
            let diem_lp = lp_o.map(|(_, d)| (d.padj * 100.0).round().clamp(0.0, 100.0) as u8);
            let ly_lp = lp_o.filter(|_| diem_lp.is_some_and(|d| d < MOC_TRANG)).map(|(t, d)| ly_do_lp(t, d, tho[i].trim().is_empty()));
            match (diem_lp, qt) {
                (Some(d), None) => Some(DiemO { diem: d, ly_do: ly_lp.unwrap_or_default() }),
                (Some(d), Some(r)) => Some(DiemO { diem: d.min(TRAN_QUY_TAC), ly_do: ly_lp.map_or(r.clone(), |l| format!("{r}; {l}")) }),
                (None, Some(r)) if lp.is_none() => Some(DiemO { diem: TRAN_QUY_TAC, ly_do: format!("{r} ({})", LY_DO_CHI_QUY_TAC.to_lowercase()) }),
                (None, Some(r)) => Some(DiemO { diem: TRAN_QUY_TAC, ly_do: r }),
                (None, None) => None,
            }
        })
        .collect()
}

/// Điểm theo biến (lưu cùng bản ghi kết quả): chỉ các ô có điểm.
pub fn theo_bien(loai: &LoaiTaiLieu, diem: &[Option<DiemO>]) -> BTreeMap<String, DiemO> {
    loai.truong.iter().zip(diem).filter_map(|(t, d)| d.clone().map(|d| (t.bien.clone(), d))).collect()
}

/// Gộp điểm đối chiếu OCR vào điểm từng ô (cùng thứ tự trường): điểm = min, lý do nối "; " (lý do OCR chỉ ghi khi ô
/// dưới `MOC_TRANG`). Ô OCR có điểm thì bỏ câu "chỉ dựa trên quy tắc" (đã có thêm nguồn OCR).
pub fn gop_ocr(diem: &mut [Option<DiemO>], ocr: &[Option<DiemO>]) {
    let chi_qt = format!(" ({})", LY_DO_CHI_QUY_TAC.to_lowercase());
    for (o, x) in diem.iter_mut().zip(ocr) {
        let Some(x) = x else { continue };
        let ly_ocr = if x.diem < MOC_TRANG { x.ly_do.as_str() } else { "" };
        *o = Some(match o.take() {
            None => DiemO { diem: x.diem, ly_do: ly_ocr.to_string() },
            Some(d) => {
                let cu = d.ly_do.replace(&chi_qt, "");
                let ly_do = [cu.as_str(), ly_ocr].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
                DiemO { diem: d.diem.min(x.diem), ly_do }
            }
        });
    }
}

/// Đối chiếu OCR lỗi: ghi lý do vào ghi chú các ô đã có điểm (điểm giữ nguyên — chỉ từ nguồn khác).
pub fn ghi_loi_ocr(diem: &mut [Option<DiemO>], loi: &str) {
    for d in diem.iter_mut().flatten() {
        d.ly_do = if d.ly_do.is_empty() { loi.to_string() } else { format!("{}; {loi}", d.ly_do) };
    }
}

/// Tên cột các ô dưới `MOC_TRANG` (cột "Ô cần kiểm"), cách nhau dấu phẩy.
pub fn o_can_kiem(loai: &LoaiTaiLieu, diem: &[Option<DiemO>]) -> String {
    loai.truong.iter().zip(diem).filter(|(_, d)| d.as_ref().is_some_and(|d| d.diem < MOC_TRANG)).map(|(t, _)| t.ten_cot.as_str()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::{ChuanHoa, LoaiTaiLieu, Truong};
    use super::*;

    /// Loại giống Mẫu TT05: loại (danh sách), số, ký hiệu, ngày, tác giả, trích yếu.
    fn tt05() -> LoaiTaiLieu {
        let mut loai = Truong::moi("Loại tài liệu", "Loại", ChuanHoa::DanhSach, true);
        loai.bien = "loai_tai_lieu".into();
        loai.danh_sach = ["02: Quyết định", "07: Thông báo", "21: Hợp đồng", "32: Khác"].map(String::from).to_vec();
        let mut so = Truong::moi("Số", "Số văn bản", ChuanHoa::GiuNguyen, false);
        so.bien = "so".into();
        let mut kh = Truong::moi("Ký hiệu", "Ký hiệu", ChuanHoa::GiuNguyen, false);
        kh.bien = "ky_hieu".into();
        let mut ngay = Truong::moi("Ngày", "Ngày ban hành", ChuanHoa::Ngay, false);
        ngay.bien = "ngay".into();
        let mut ty = Truong::moi("Trích yếu", "Trích yếu", ChuanHoa::GiuNguyen, false);
        ty.bien = "trich_yeu".into();
        LoaiTaiLieu { ten: "TT05".into(), huong_dan: String::new(), truong: vec![loai, so, kh, ngay, ty] }
    }

    fn tk(t: &str, p: f64, top: &[(&str, f64)]) -> TokenLp {
        TokenLp { token: t.into(), lp: p.ln(), top: top.iter().map(|(a, q)| (a.to_string(), q.ln())).collect() }
    }

    fn v(ds: &[&str]) -> Vec<String> {
        ds.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn doc_logprobs_tu_phan_hoi_gemini() {
        let v = serde_json::json!({ "candidates": [{ "content": { "parts": [{ "text": "{}" }] }, "logprobsResult": {
            "chosenCandidates": [{ "token": "{", "logProbability": -0.1 }, { "token": "}", "logProbability": 0.0 }],
            "topCandidates": [{ "candidates": [{ "token": "{", "logProbability": -0.1 }, { "token": "[", "logProbability": -2.5 }] }]
        } }] });
        let t = doc_logprobs(&v).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].token.as_str(), t[0].top.len(), t[1].top.len()), ("{", 2, 0), "thiếu top ở vị trí sau → rỗng");
        assert!(doc_logprobs(&serde_json::json!({ "candidates": [{}] })).is_none());
    }

    #[test]
    fn ghep_token_theo_vi_tri_tinh_ca_dau_dong_va_o_trong() {
        // {"so": "762", "ky_hieu": ""}
        let tok = vec![
            tk("{\"so\": \"", 1.0, &[]),
            tk("76", 0.99, &[]),
            tk("2", 0.87, &[("2", 0.87), ("a", 0.08)]),
            tk("\", \"ky_hieu\":", 1.0, &[]),
            tk(" \"\"", 0.95, &[(" \"\"", 0.95), (" \"", 0.05)]),
            tk("}", 1.0, &[]),
        ];
        let txt: String = tok.iter().map(|t| t.token.as_str()).collect();
        let d = ghep_truong(&txt, &tok, &["so", "ky_hieu", "khong_co"]).unwrap();
        let so = d[0].unwrap();
        assert!((so.padj - 0.87).abs() < 1e-9 && so.i_thap == 2, "điểm = token thấp nhất trong ô");
        assert!((d[1].unwrap().padj - 0.95).abs() < 1e-9, "ô trống = xác suất token \"\"");
        assert_eq!(d[2], None);
        // Dấu " đóng không chắc (mô hình định viết tiếp) → kéo điểm ô xuống
        let tok2 = vec![tk("{\"so\": \"", 1.0, &[]), tk("76", 1.0, &[]), tk("\"}", 0.6, &[("\"}", 0.6), ("a", 0.4)])];
        let txt2: String = tok2.iter().map(|t| t.token.as_str()).collect();
        assert!((ghep_truong(&txt2, &tok2, &["so"]).unwrap()[0].unwrap().padj - 0.6).abs() < 1e-9);
        assert!(ghep_truong("{\"so\": \"1\"}", &tok2, &["so"]).is_none(), "token không khớp câu trả lời → bỏ logprobs");
    }

    #[test]
    fn padj_cong_phuong_an_chi_khac_hoa_thuong_va_dau_cham_cuoi() {
        assert!((p_hieu_dung(&tk(" Khu", 0.6, &[(" Khu", 0.6), (" khu", 0.35), (" Xã", 0.05)])) - 0.95).abs() < 1e-9);
        assert!((p_hieu_dung(&tk("\",", 0.647, &[("\",", 0.647), (".\",", 0.353)])) - 1.0).abs() < 1e-9, "dấu chấm cuối được gộp");
        assert!((p_hieu_dung(&tk("2", 0.87, &[("2", 0.87), ("a", 0.08)])) - 0.87).abs() < 1e-9, "phương án khác chữ không cộng");
        assert!((p_hieu_dung(&tk("x", 0.3, &[])) - 0.3).abs() < 1e-9, "không có top → xác suất token đã chọn");
        assert_eq!(khoang_gia_tri(r#"{"a": "x\"y", "b": null}"#, "a"), Some((7, 12)));
        assert_eq!(khoang_gia_tri(r#"{"a": "x\"y", "b": null}"#, "b"), Some((19, 23)));
        assert_eq!(khoang_gia_tri(r#"{"t": "\"a\": 1", "a": "z"}"#, "a"), Some((24, 26)), "khoá thật sau chuỗi có dấu \\\"");
    }

    #[test]
    fn quy_tac_ngay_so_ky_hieu_danh_sach() {
        let l = tt05();
        let qt = |g: &[&str]| quy_tac(&l, &v(g), &v(g));
        assert_eq!(qt(&["02: Quyết định", "117/2019", "/QĐ-UBND", "09/10/2020", "x"]), vec![None; 5]);
        assert_eq!(qt(&["32: Khác", "QH-06", "", "06/2020", "x"]), vec![None; 5], "không ký hiệu: chấp nhận mm/yyyy; số chữ-số");
        assert_eq!(qt(&["07: Thông báo", "348", "-TB/BCSĐ", "03/07/2020", "x"]), vec![None; 5], "ký hiệu văn bản Đảng");
        let r = qt(&["21: Hợp đồng", "117", "/HD-TVLNV", "2020", ""]);
        assert_eq!(r[2].as_deref(), Some("ký hiệu viết QD/HD, thiếu chữ Đ"));
        assert_eq!(r[3].as_deref(), Some("văn bản có ký hiệu mà ngày thiếu ngày/tháng"));
        let r = qt(&["02: Quyết định", "76 a", "QĐ-UB", "31/02/2020", ""]);
        assert!(r[1].is_some() && r[2].is_some());
        assert_eq!(r[3].as_deref(), Some("ngày không có thật"));
        assert_eq!(qt(&["07: Thông báo", "1", "/QĐ-UBND", "01/01/2020", ""])[2].as_deref(), Some("mã QĐ trong ký hiệu không khớp loại \"07: Thông báo\""));
        assert_eq!(qt(&["", "", "/QĐ-UBND", "", ""])[3].as_deref(), Some("văn bản có ký hiệu mà trống ngày"));
        assert_eq!(qt(&["", "", "", "15/13/2020", ""])[3].as_deref(), Some("ngày không có thật"));
        assert_eq!(qt(&["", "", "", "ngày 5 tháng 3", ""])[3].as_deref(), Some("ngày sai dạng dd/mm/yyyy"));
        assert_eq!(qt(&["", "", "", "01/01/2999", ""])[3].as_deref(), Some("năm ngoài khoảng hợp lý"));
        // Danh sách: mô hình trả giá trị không khớp → chuẩn hoá để trống → báo
        let r = quy_tac(&l, &v(&["", "", "", "", ""]), &v(&["Nghị định", "", "", "", ""]));
        assert_eq!(r[0].as_deref(), Some("giá trị không thuộc danh sách"));
        assert_eq!(quy_tac(&l, &v(&["", "", "", "", ""]), &v(&["", "", "", "", ""]))[0].as_deref(), Some("trống (trường bắt buộc, chọn trong danh sách)"));
        assert!(thieu_d("/QD-UBND") && !thieu_d("/HDND-VP") && !thieu_d("/QĐ-UBND"));
    }

    #[test]
    fn cham_ket_hop_logprobs_va_quy_tac() {
        let l = tt05();
        let txt = r#"{"loai_tai_lieu": "21: Hợp đồng", "so": "762", "ky_hieu": "/HD-TVLNV", "ngay": "11/07/2019", "trich_yeu": ""}"#;
        // Token: mỗi ký tự 1 token xác suất 1, riêng "2" của số 0,41 (phương án 'a')
        let mut tok: Vec<TokenLp> = txt.chars().map(|c| tk(&c.to_string(), 1.0, &[])).collect();
        let i2 = txt[..txt.find("762").unwrap()].chars().count() + 2; // chỉ số theo ký tự (token), không theo byte
        tok[i2] = tk("2", 0.41, &[("2", 0.41), ("a", 0.3)]);
        let gt = v(&["21: Hợp đồng", "762", "/HD-TVLNV", "11/07/2019", ""]);
        let d = cham(&l, txt, Some(&tok), &gt);
        assert_eq!(d[0], Some(DiemO { diem: 100, ly_do: String::new() }));
        assert_eq!(d[1], Some(DiemO { diem: 41, ly_do: "chữ '2' không chắc (có thể là 'a')".into() }));
        assert_eq!(d[1].as_ref().unwrap().ghi_chu(), "Độ tin cậy 41% — chữ '2' không chắc (có thể là 'a')");
        assert_eq!(d[2], Some(DiemO { diem: 79, ly_do: "ký hiệu viết QD/HD, thiếu chữ Đ".into() }), "vi phạm quy tắc → tối đa 79");
        assert_eq!(diem_dong(d.iter().flatten()), Some(41));
        assert_eq!(o_can_kiem(&l, &d), "Số, Ký hiệu");
        // Không có logprobs: chỉ quy tắc, ô qua quy tắc không có điểm
        let d = cham(&l, txt, None, &gt);
        assert_eq!(d.iter().map(|x| x.as_ref().map(|x| x.diem)).collect::<Vec<_>>(), [None, None, Some(79), None, None]);
        assert!(d[2].as_ref().unwrap().ly_do.ends_with("(mô hình này không trả xác suất chữ, điểm chỉ dựa trên quy tắc)"));
        assert_eq!(theo_bien(&l, &d).keys().collect::<Vec<_>>(), ["ky_hieu"]);
    }

    #[test]
    fn bac_mau_va_trang_thai_dong() {
        assert_eq!([None, Some(100), Some(98), Some(97), Some(90), Some(89), Some(80), Some(79), Some(0)].map(Bac::cua), [Bac::Trang, Bac::Trang, Bac::Trang, Bac::VangNhat, Bac::VangNhat, Bac::Vang, Bac::Vang, Bac::Cam, Bac::Cam]);
        assert_eq!(Bac::Trang.mau(), None);
        assert!(Bac::TAT_CA[1..].iter().all(|b| b.mau().is_some()));
        assert_eq!(trang_thai(false, Some(80)), "OK", "không có ô cam");
        assert_eq!(trang_thai(false, Some(79)), "Cần kiểm");
        assert_eq!(trang_thai(false, None), "OK", "không có điểm: như trước");
        assert_eq!(trang_thai(true, Some(100)), "Lỗi");
        assert!(bang_thang_mau().iter().flatten().any(|o| o.contains("không có nghĩa chắc chắn đúng")));
        assert!(bang_thang_mau().iter().flatten().any(|o| o.contains("đối chiếu OCR")));
        assert_eq!(Bac::VangNhat.khoang(), "90–97");
        assert_eq!(Bac::Vang.khoang(), "80–89");
    }

    #[test]
    fn gop_diem_ocr_lay_min_va_noi_ly_do() {
        let o = |d: u8, l: &str| Some(DiemO { diem: d, ly_do: l.into() });
        let chi_qt = format!("ngày thiếu ({})", LY_DO_CHI_QUY_TAC.to_lowercase());
        let mut d = vec![None, o(79, &chi_qt), o(95, "chữ '2' không chắc"), None, o(100, "")];
        gop_ocr(&mut d, &[o(99, "khớp"), o(30, "OCR đọc: 10/02/2020"), o(61, "OCR không chắc ký tự '2' (0,37)"), None, o(99, "")]);
        assert_eq!(d[0], o(99, ""), "OCR trắng: không ghi lý do");
        assert_eq!(d[1], o(30, "ngày thiếu; OCR đọc: 10/02/2020"), "bỏ câu chỉ dựa trên quy tắc khi có OCR");
        assert_eq!(d[2], o(61, "chữ '2' không chắc; OCR không chắc ký tự '2' (0,37)"));
        assert_eq!(d[3], None, "ô OCR không chấm: giữ nguyên");
        assert_eq!(d[4], o(99, ""));
        ghi_loi_ocr(&mut d, "Không đối chiếu được OCR: 500");
        assert_eq!(d[4], o(99, "Không đối chiếu được OCR: 500"));
        assert_eq!(d[3], None);
    }
}
