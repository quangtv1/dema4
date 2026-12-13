//! Đối chiếu từng ô mô hình đọc với văn bản OCR trang đầu (Document AI, kèm độ chắc và khung từng chữ / ký tự) → điểm
//! 0–100, lý do / gợi ý sửa ("OCR đọc: 10/02/2020", "OCR không chắc ký tự '2' (0,37)") và vùng của giá trị trên trang
//! (tô trong khung xem PDF). Gộp vào điểm tin cậy bằng `diem_tin_cay::gop_ocr` (điểm ô = min các nguồn).
//!
//! - Số, Ký hiệu, Ngày: khớp chặt (bỏ khoảng trắng, không phân biệt hoa/thường nhưng phân biệt Đ/D); điểm theo ký tự OCR
//!   kém chắc nhất trong đoạn khớp, ký tự dưới `KY_TU_KHONG_CHAC` thì hạ điểm. Không thấy → điểm thấp, kèm giá trị
//!   cùng dạng OCR đọc được (nếu có).
//! - Cơ quan, Trích yếu, Địa chỉ… (trường dài): khớp mờ theo độ phủ (khối ≥ 3 ký tự liền theo đúng thứ tự); đạt khi
//!   phủ ≥ `PHU_DAT`. Cơ quan thử thêm dạng viết tắt (UBND / Ủy ban nhân dân…).
//! - Mỗi ô thử cả giá trị đã chuẩn hoá và giá trị gốc mô hình trả (chữ in trên văn bản), lấy kết quả tốt hơn.
//! - Ô trống, trường lấy ở trang cuối, trường danh sách (trừ loại văn bản): không đối chiếu.
//! - Bỏ nhiễu đã biết khi tìm giá trị: số / ngày trong dấu "Công văn đến", "Đến số", chữ ký số ("Ký bởi", "Signed by",
//!   "Thời gian ký"), số trang.
//! - Vùng: khung các chữ OCR của đoạn khớp, gộp theo dòng; không khớp chặt thì khung của giá trị gần nhất OCR đọc được,
//!   đánh dấu "gần đúng". Toạ độ 0–1 theo trang như hiển thị (đã quy đổi phép xoay / nắn thẳng Document AI báo trong
//!   `transforms`, vd trang PDF có /Rotate). OCR không cho khung thì giữ khung mô hình tự ước lượng (`box_2d`, nếu có).
//! - Số, Ký hiệu, Ngày có nhiều chỗ khớp: gần khung mô hình ước lượng nhất; không có khung đó thì chỗ đầu tiên ở nửa trên
//!   trang. Chữ nằm trong dấu "Công văn đến" (dòng có "Công văn đến" / "Đến số" / "Ngày đến" và vài dòng kề) bị loại.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::chay::KetQua;
use super::diem_tin_cay::DiemO;
use super::loai_tai_lieu::{ChuanHoa, LayTrang, LoaiTaiLieu, Truong};

/// Ký tự OCR có độ chắc dưới mức này → "OCR không chắc ký tự" và hạ điểm (tạm, đo trên 3 ví dụ).
pub const KY_TU_KHONG_CHAC: f64 = 0.5;
/// Độ phủ đạt của trường dài.
pub const PHU_DAT: f64 = 0.97;
/// Điểm khi không thấy giá trị (Số, Ký hiệu, Ngày) / OCR đọc ra giá trị khác.
const DIEM_KHONG_THAY: f64 = 0.3;
/// Điểm khi không thấy tên loại văn bản.
const DIEM_KHONG_THAY_LOAI: f64 = 0.5;
/// Điểm khi trường dài không khớp đoạn nào.
const DIEM_KHONG_THAY_DAI: f64 = 0.2;
/// Khớp nhưng khác hoa/thường: tối đa mức này (vàng).
const TRAN_KHAC_HOA: f64 = 0.85;
/// Số / ký hiệu "OCR đọc" chỉ lấy ở phần đầu trang (phần tiêu đề văn bản).
const DAU_TRANG: usize = 600;
/// Chữ đứng ngay trước đoạn khớp cho biết đoạn đó là nhiễu (dấu công văn đến, chữ ký số).
const NHIEU: [&str; 7] = ["công văn đến", "cv đến", "văn bản đến", "đến số", "ký bởi", "signed by", "thời gian ký"];
/// Cửa sổ chữ đứng trước để nhận nhiễu.
const CUA_SO_NHIEU: usize = 50;
/// Loại văn bản không in tên trên văn bản: không đối chiếu.
const LOAI_KHONG_IN: [&str; 2] = ["Khác", "Công văn"];
/// Viết tắt cơ quan có sẵn (ngoài các dòng `viết tắt => đầy đủ` trong danh sách của trường).
const VIET_TAT: [(&str, &str); 2] = [("UBND", "Ủy ban nhân dân"), ("HĐND", "Hội đồng nhân dân")];
/// Dấu thanh kiểu cũ → kiểu mới (cùng độ dài 2 ký tự: giữ được vị trí).
const DAU_KIEU_CU: [(&str, &str); 15] = [
    ("oà", "òa"), ("oá", "óa"), ("oả", "ỏa"), ("oã", "õa"), ("oạ", "ọa"),
    ("oè", "òe"), ("oé", "óe"), ("oẻ", "ỏe"), ("oẽ", "õe"), ("oẹ", "ọe"),
    ("uỳ", "ùy"), ("uý", "úy"), ("uỷ", "ủy"), ("uỹ", "ũy"), ("uỵ", "ụy"),
];
/// Toạ độ khung lưu dạng số nguyên phần vạn (0–10000) của bề rộng / chiều cao trang.
pub const THANG_KHUNG: f32 = 10000.0;
/// Hậu tố khoá khung mô hình tự ước lượng trong câu trả lời JSON: `<biến>_box_2d` = [ymin, xmin, ymax, xmax], thang 0–1000.
pub const HAU_TO_KHUNG: &str = "_box_2d";
/// Hậu tố khoá số trang của khung (`<biến>_box_2d_trang`): trang thứ mấy của tài liệu đã gửi (trang đầu = 1).
pub const HAU_TO_TRANG_KHUNG: &str = "_box_2d_trang";
/// Khung mô hình ước lượng thường hụt mép chữ: nới thêm tỉ lệ này mỗi chiều khi tô.
const NOI_KHUNG_MO_HINH: f32 = 0.15;
/// Cụm chữ của dấu "Công văn đến" đóng trên văn bản: dòng chứa cụm và vài dòng kề là vùng dấu (bỏ khi tìm Số / Ngày).
const DAU_DEN: [&str; 6] = ["công văn đến", "cv đến", "văn bản đến", "đến số", "số đến", "ngày đến"];
/// Vùng dấu tính từ dòng chứa cụm: lên trên / xuống dưới bao nhiêu lần chiều cao dòng; bề rộng tối thiểu (0–1).
const DAU_LEN: f32 = 1.5;
const DAU_XUONG: f32 = 4.5;
const DAU_RONG: f32 = 0.25;

/// Vùng của giá trị 1 ô trên trang PDF (lưu cùng điểm trong bản ghi kết quả).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VungOcr {
    /// Trang (đánh số từ 1) của file PDF gốc.
    pub trang: u32,
    /// Mỗi dòng 1 khung [trái, trên, phải, dưới], phần vạn của trang như hiển thị (góc trên trái = 0).
    pub khung: Vec<[u16; 4]>,
    /// Không khớp chặt: khung của giá trị gần nhất OCR đọc được (vẽ nét đứt).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gan_dung: bool,
    /// Khung do mô hình đọc tự ước lượng (`box_2d`), không phải khớp OCR (vẽ nét chấm, nhãn "Vùng do mô hình ước lượng").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uoc_luong: bool,
}

impl VungOcr {
    /// Khung dạng 0–1 (trái, trên, phải, dưới).
    pub fn khung_01(&self) -> Vec<[f32; 4]> {
        self.khung.iter().map(|k| k.map(|x| x as f32 / THANG_KHUNG)).collect()
    }

    /// Tâm khung bao mọi dòng (0–1).
    pub fn tam(&self) -> Option<(f32, f32)> {
        let k = self.khung_01();
        let b = k.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        Some(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0))
    }
}

fn so_khung(v: &Value) -> Option<f32> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).map(|x| x as f32).filter(|x| x.is_finite() && (0.0..=1000.0).contains(x))
}

/// `box_2d` mô hình trả ([ymin, xmin, ymax, xmax], thang 0–1000; chấp nhận lồng 1 lớp [[…]]) → [trái, trên, phải, dưới]
/// 0–1. Thiếu, sai dạng, ngoài thang, khung rỗng → `None`.
pub fn doc_box_2d(v: &Value) -> Option<[f32; 4]> {
    let a = v.as_array()?;
    let a = match a.as_slice() {
        [x] if x.is_array() => x.as_array()?,
        _ => a,
    };
    let [y0, x0, y1, x1] = a.as_slice() else { return None };
    let [y0, x0, y1, x1] = [so_khung(y0)?, so_khung(x0)?, so_khung(y1)?, so_khung(x1)?];
    (x1 > x0 && y1 > y0).then_some([x0 / 1000.0, y0 / 1000.0, x1 / 1000.0, y1 / 1000.0])
}

/// Nới khung 0–1 thêm `ti_le` mỗi chiều quanh tâm, giữ trong trang.
pub fn noi_khung(k: [f32; 4], ti_le: f32) -> [f32; 4] {
    let (dx, dy) = ((k[2] - k[0]) * ti_le / 2.0, (k[3] - k[1]) * ti_le / 2.0);
    [(k[0] - dx).max(0.0), (k[1] - dy).max(0.0), (k[2] + dx).min(1.0), (k[3] + dy).min(1.0)]
}

fn sang_phan_van(k: [f32; 4]) -> [u16; 4] {
    k.map(|x| (x.clamp(0.0, 1.0) * THANG_KHUNG).round() as u16)
}

/// Trang thứ mấy (từ 1) của tài liệu đã gửi trong khoá `<biến>_box_2d_trang`: thiếu → 1; sai dạng / ngoài 1..=`so` →
/// `None` (bỏ khung).
fn trang_khung(v: Option<&Value>, so: usize) -> Option<usize> {
    let Some(v) = v else { return Some(1) };
    let t = v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))? as usize;
    (1..=so.max(1)).contains(&t).then_some(t)
}

/// Khung mô hình tự ước lượng từng ô (cùng thứ tự `loai.truong`) từ câu trả lời JSON `m`, đã nới `NOI_KHUNG_MO_HINH`.
/// `trang_gui[k]`: trang của file gốc là trang thứ k+1 của tài liệu đã gửi mô hình (trống = gửi cả file, trang giữ
/// nguyên). Ô trống, loại văn bản không in tên trên trang, khung / số trang sai dạng → `None`.
pub fn vung_mo_hinh(loai: &LoaiTaiLieu, m: &serde_json::Map<String, Value>, gia_tri: &[String], trang_gui: &[usize]) -> Vec<Option<VungOcr>> {
    loai.truong
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let v = gia_tri.get(i).map_or("", |s| s.trim());
            if v.is_empty() || (t.chuan_hoa == ChuanHoa::DanhSach && t.bien.starts_with("loai") && loai_khong_in(v)) {
                return None;
            }
            let k = doc_box_2d(m.get(&format!("{}{HAU_TO_KHUNG}", t.bien))?)?;
            let so = trang_khung(m.get(&format!("{}{HAU_TO_TRANG_KHUNG}", t.bien)), if trang_gui.is_empty() { usize::MAX } else { trang_gui.len() })?;
            let trang = if trang_gui.is_empty() { so } else { trang_gui[so - 1] };
            Some(VungOcr { trang: trang as u32, khung: vec![sang_phan_van(noi_khung(k, NOI_KHUNG_MO_HINH))], gan_dung: false, uoc_luong: true })
        })
        .collect()
}

/// Tên loại văn bản (giá trị danh sách "32: Khác") không in trên văn bản.
fn loai_khong_in(v: &str) -> bool {
    let ten = v.split_once(':').map_or(v, |(_, t)| t).trim();
    LOAI_KHONG_IN.iter().any(|l| l.eq_ignore_ascii_case(ten) || *l == ten)
}

/// Văn bản OCR 1 trang: các ký tự + (đầu, cuối, độ chắc) của từng chữ (token) và từng ký tự (symbol), vị trí tính theo
/// ký tự của văn bản như Document AI trả; khung từng chữ (0–1 theo trang như hiển thị).
#[derive(Debug, Clone, PartialEq)]
pub struct VanBanOcr {
    pub chu: Vec<char>,
    pub tok: Vec<(usize, usize, f64)>,
    pub sym: Vec<(usize, usize, f64)>,
    /// Khung [trái, trên, phải, dưới] của từng chữ (cùng thứ tự `tok`); thiếu = `None`.
    pub hop: Vec<Option<[f32; 4]>>,
    /// Trang (đánh số từ 1) của file gốc chứa từng chữ (cùng thứ tự `tok`); trống = trang 1.
    pub trang_tok: Vec<u32>,
    /// Vùng dấu "Công văn đến" (trang, khung 0–1), tính từ khung chữ.
    vung_dau: Vec<(u32, [f32; 4])>,
    /// Chữ thường của `chu` (cùng vị trí).
    thuong: Vec<char>,
    /// Khoá so khớp mờ (chữ thường, chỉ chữ / số, dấu thanh kiểu mới) và vị trí gốc từng ký tự khoá.
    khoa: Vec<char>,
    ix: Vec<usize>,
}

/// Kết quả đối chiếu 1 ô: điểm 0–1, lý do, các đoạn chữ OCR khớp (vị trí ký tự), khớp gần đúng.
#[derive(Debug, Clone, PartialEq)]
struct Cham {
    diem: f64,
    ly_do: String,
    doan: Vec<(usize, usize)>,
    gan_dung: bool,
}

impl Cham {
    fn moi(diem: f64, ly_do: impl Into<String>, doan: Vec<(usize, usize)>, gan_dung: bool) -> Self {
        Self { diem, ly_do: ly_do.into(), doan, gan_dung }
    }

    #[cfg(test)]
    fn dl(&self) -> (f64, String) {
        (self.diem, self.ly_do.clone())
    }
}

fn chi_so(v: &Value) -> usize {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0) as usize
}

fn thuong(c: char) -> char {
    match c {
        'Ð' | 'ð' => 'đ',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Khoá so khớp mờ của `s` (đã NFC): (ký tự khoá, vị trí gốc).
fn khoa_mo(s: &[char]) -> (Vec<char>, Vec<usize>) {
    let (mut k, mut ix) = (Vec::new(), Vec::new());
    for (i, c) in s.iter().enumerate() {
        if c.is_alphanumeric() {
            k.push(thuong(*c));
            ix.push(i);
        }
    }
    for (cu, moi) in DAU_KIEU_CU {
        let (cu, moi): (Vec<char>, Vec<char>) = (cu.chars().collect(), moi.chars().collect());
        for i in 0..k.len().saturating_sub(1) {
            if k[i] == cu[0] && k[i + 1] == cu[1] {
                k[i] = moi[0];
                k[i + 1] = moi[1];
            }
        }
    }
    (k, ix)
}

fn nfc(s: &str) -> Vec<char> {
    s.nfc().map(|c| if c == 'Ð' { 'Đ' } else { c }).collect()
}

// ----- toạ độ -----

/// Ma trận 3×3 (hàng) của phép biến đổi phẳng.
pub type MaTran = [[f64; 3]; 3];

fn nhan(a: &MaTran, b: &MaTran) -> MaTran {
    let mut c = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            c[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    c
}

fn nghich_dao(m: &MaTran) -> Option<MaTran> {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-12 {
        return None;
    }
    let k = 1.0 / det;
    Some([
        [(e * i - f * h) * k, (c * h - b * i) * k, (b * f - c * e) * k],
        [(f * g - d * i) * k, (a * i - c * g) * k, (c * d - a * f) * k],
        [(d * h - e * g) * k, (b * g - a * h) * k, (a * e - b * d) * k],
    ])
}

fn ap(m: &MaTran, x: f64, y: f64) -> (f64, f64) {
    let w = m[2][0] * x + m[2][1] * y + m[2][2];
    let w = if w.abs() < 1e-12 { 1.0 } else { w };
    ((m[0][0] * x + m[0][1] * y + m[0][2]) / w, (m[1][0] * x + m[1][1] * y + m[1][2]) / w)
}

/// 1 phần tử `pages[].transforms` (ma trận OpenCV: `rows`, `cols`, `type` 6 = số thực 64 bit / 5 = 32 bit, `data`
/// base64) → ma trận 3×3. Dạng khác → `None`.
fn ma_tran(v: &Value) -> Option<MaTran> {
    use base64::Engine;
    let (hang, cot, kieu) = (v["rows"].as_u64()? as usize, v["cols"].as_u64()? as usize, v["type"].as_u64()?);
    let b = base64::engine::general_purpose::STANDARD.decode(v["data"].as_str()?).ok()?;
    let so: Vec<f64> = match kieu {
        6 => b.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap_or_default())).collect(),
        5 => b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap_or_default()) as f64).collect(),
        _ => return None,
    };
    if !(hang == 2 || hang == 3) || cot != 3 || so.len() < hang * 3 {
        return None;
    }
    let mut m = [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    for i in 0..hang {
        for j in 0..3 {
            m[i][j] = so[i * 3 + j];
        }
    }
    Some(m)
}

/// Quy đổi toạ độ 0–1 trên ảnh Document AI đã xử lý (kích thước `rong` × `cao` px, có thể đã xoay / nắn thẳng theo
/// `bien_doi` áp lần lượt lên ảnh gốc) về toạ độ 0–1 trên trang gốc như hiển thị. Không có phép biến đổi → giữ nguyên.
pub struct QuyDoi {
    nguoc: Option<(MaTran, f64, f64, f64, f64)>,
    rong: f64,
    cao: f64,
}

impl QuyDoi {
    pub fn moi(rong: f64, cao: f64, bien_doi: &[MaTran]) -> Self {
        let tong = bien_doi.iter().fold([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], |acc, t| nhan(t, &acc));
        let nguoc = (!bien_doi.is_empty() && rong > 0.0 && cao > 0.0).then(|| nghich_dao(&tong)).flatten().map(|n| {
            // Khung trang gốc: ảnh 4 góc của ảnh đã xử lý qua phép ngược
            let goc = [(0.0, 0.0), (rong, 0.0), (0.0, cao), (rong, cao)].map(|(x, y)| ap(&n, x, y));
            let (x0, x1) = goc.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
            let (y0, y1) = goc.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
            (n, x0, y0, (x1 - x0).max(1e-9), (y1 - y0).max(1e-9))
        });
        Self { nguoc, rong, cao }
    }

    pub fn diem(&self, x: f64, y: f64) -> (f64, f64) {
        match &self.nguoc {
            None => (x, y),
            Some((n, x0, y0, w, h)) => {
                let (px, py) = ap(n, x * self.rong, y * self.cao);
                (((px - x0) / w).clamp(0.0, 1.0), ((py - y0) / h).clamp(0.0, 1.0))
            }
        }
    }

    /// Khung bao các đỉnh 0–1 sau quy đổi.
    pub fn khung(&self, dinh: &[(f64, f64)]) -> Option<[f32; 4]> {
        if dinh.is_empty() {
            return None;
        }
        let p: Vec<(f64, f64)> = dinh.iter().map(|(x, y)| self.diem(*x, *y)).collect();
        let f = |g: fn(f64, f64) -> f64, d: f64, k: fn(&(f64, f64)) -> f64| p.iter().map(k).fold(d, g) as f32;
        Some([f(f64::min, 1.0, |q| q.0), f(f64::min, 1.0, |q| q.1), f(f64::max, 0.0, |q| q.0), f(f64::max, 0.0, |q| q.1)])
    }
}

/// Gộp khung các chữ thành khung từng dòng: chữ kế tiếp (theo thứ tự văn bản) có tâm dọc nằm trong dòng đang gộp thì
/// nối vào, không thì mở dòng mới.
pub fn gop_dong(hop: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let mut dong: Vec<[f32; 4]> = Vec::new();
    for h in hop {
        let tam = (h[1] + h[3]) / 2.0;
        match dong.last_mut() {
            Some(d) if tam >= d[1] && tam <= d[3] => *d = [d[0].min(h[0]), d[1].min(h[1]), d[2].max(h[2]), d[3].max(h[3])],
            _ => dong.push(*h),
        }
    }
    dong
}

/// Khung bao các khung.
fn hop_bao(k: impl IntoIterator<Item = [f32; 4]>) -> Option<[f32; 4]> {
    k.into_iter().reduce(|p, q| [p[0].min(q[0]), p[1].min(q[1]), p[2].max(q[2]), p[3].max(q[3])])
}

impl VanBanOcr {
    /// Từ phản hồi `:process` (`document.text`, `document.pages[]`: tokens / symbols, khung chữ, kích thước, phép biến
    /// đổi — mỗi trang 1 phép quy đổi riêng). `trang_goc[k]`: trang của file gốc ứng với trang thứ k của phản hồi
    /// (thiếu → `pageNumber`).
    pub fn tu_phan_hoi(v: &Value, trang_goc: &[usize]) -> Result<Self, String> {
        let d = &v["document"];
        if !d.is_object() {
            return Err("Document AI không trả kết quả OCR".into());
        }
        let (mut tok, mut sym, mut hop, mut trang_tok) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (k, trang) in d["pages"].as_array().into_iter().flatten().enumerate() {
            let so = trang_goc.get(k).copied().or_else(|| trang["pageNumber"].as_u64().map(|x| x as usize)).unwrap_or(k + 1).max(1) as u32;
            let bien_doi: Vec<MaTran> = trang["transforms"].as_array().map(|a| a.iter().filter_map(ma_tran).collect()).unwrap_or_default();
            let qd = QuyDoi::moi(trang["dimension"]["width"].as_f64().unwrap_or(0.0), trang["dimension"]["height"].as_f64().unwrap_or(0.0), &bien_doi);
            let doan = |x: &Value| {
                let l = &x["layout"];
                let s = &l["textAnchor"]["textSegments"][0];
                let dinh: Vec<(f64, f64)> = l["boundingPoly"]["normalizedVertices"].as_array().into_iter().flatten().map(|p| (p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0))).collect();
                ((chi_so(&s["startIndex"]), chi_so(&s["endIndex"]), l["confidence"].as_f64().unwrap_or(0.0)), qd.khung(&dinh))
            };
            for x in trang["tokens"].as_array().into_iter().flatten() {
                let (t, h) = doan(x);
                tok.push(t);
                hop.push(h);
                trang_tok.push(so);
            }
            sym.extend(trang["symbols"].as_array().into_iter().flatten().map(|x| doan(x).0));
        }
        let mut o = Self::moi(d["text"].as_str().unwrap_or_default(), tok, sym);
        o.hop = hop;
        o.trang_tok = trang_tok;
        o.tinh_vung_dau();
        Ok(o)
    }

    /// Ghép văn bản OCR của nhiều lần gọi (các khối trang, theo thứ tự trang): nối chữ (xuống dòng giữa các khối), dời
    /// vị trí chữ / ký tự, giữ trang gốc từng chữ.
    pub fn ghep(ds: Vec<VanBanOcr>) -> VanBanOcr {
        let mut it = ds.into_iter();
        let Some(mut o) = it.next() else { return Self::moi("", vec![], vec![]) };
        for b in it {
            let n = o.chu.len() + 1;
            let mut chu: String = o.chu.iter().collect();
            chu.push('\n');
            chu.extend(b.chu.iter());
            let mut tok = std::mem::take(&mut o.tok);
            tok.extend(b.tok.iter().map(|(x, y, c)| (x + n, y + n, *c)));
            let mut sym = std::mem::take(&mut o.sym);
            sym.extend(b.sym.iter().map(|(x, y, c)| (x + n, y + n, *c)));
            let (mut hop, mut trang_tok) = (std::mem::take(&mut o.hop), std::mem::take(&mut o.trang_tok));
            hop.resize(tok.len() - b.tok.len(), None);
            trang_tok.resize(tok.len() - b.tok.len(), 1);
            hop.extend(b.hop.iter().copied().chain(std::iter::repeat(None)).take(b.tok.len()));
            trang_tok.extend((0..b.tok.len()).map(|k| b.trang_cua(k)));
            o = Self::moi(&chu, tok, sym);
            o.hop = hop;
            o.trang_tok = trang_tok;
        }
        o.tinh_vung_dau();
        o
    }

    /// Trang gốc của chữ thứ `k` (không có thông tin trang → 1).
    fn trang_cua(&self, k: usize) -> u32 {
        self.trang_tok.get(k).copied().unwrap_or(1)
    }

    /// Các trang gốc có chữ OCR (tăng dần).
    pub fn cac_trang(&self) -> Vec<u32> {
        let mut t: Vec<u32> = (0..self.tok.len()).map(|k| self.trang_cua(k)).collect();
        t.sort_unstable();
        t.dedup();
        t
    }

    /// Khung các chữ giao một trong các đoạn: chỉ lấy trên trang của chữ có khung đầu tiên (giá trị không vắt qua trang).
    fn hop_doan(&self, doan: &[(usize, usize)]) -> Option<(u32, Vec<[f32; 4]>)> {
        let mut trang = None;
        let mut hop = Vec::new();
        for (k, (x, y, _)) in self.tok.iter().enumerate() {
            if !doan.iter().any(|(a, b)| x < b && y > a) {
                continue;
            }
            if let Some(Some(h)) = self.hop.get(k) {
                let t = self.trang_cua(k);
                if *trang.get_or_insert(t) == t {
                    hop.push(*h);
                }
            }
        }
        trang.map(|t| (t, hop))
    }

    /// Tìm vùng dấu "Công văn đến": khung dòng văn bản chứa cụm của dấu, nới lên / xuống theo chiều cao dòng, đủ rộng.
    fn tinh_vung_dau(&mut self) {
        let mut vung = Vec::new();
        for cum in DAU_DEN {
            let mut i = 0;
            while i < self.thuong.len() {
                let Some(z) = self.co_chu(i, cum) else {
                    i += 1;
                    continue;
                };
                // Dòng văn bản (giữa 2 dấu xuống dòng) chứa cụm
                let a = self.chu[..i].iter().rposition(|c| *c == '\n').map_or(0, |p| p + 1);
                let b = self.chu[z..].iter().position(|c| *c == '\n').map_or(self.chu.len(), |p| z + p);
                if let Some((t, d)) = self.hop_doan(&[(a, b)]).and_then(|(t, h)| hop_bao(h).map(|d| (t, d))) {
                    let h = (d[3] - d[1]).max(0.005);
                    let x1 = d[2].max(d[0] + DAU_RONG);
                    vung.push((t, [(d[0] - 0.02).max(0.0), (d[1] - DAU_LEN * h).max(0.0), (x1 + 0.02).min(1.0), (d[3] + DAU_XUONG * h).min(1.0)]));
                }
                i = z;
            }
        }
        self.vung_dau = vung;
    }

    /// (trang, tâm) khung các chữ giao đoạn [a, b) (0–1); không có khung → `None`.
    fn tam(&self, a: usize, b: usize) -> Option<(u32, f32, f32)> {
        let (t, h) = self.hop_doan(&[(a, b)])?;
        let k = hop_bao(h)?;
        Some((t, (k[0] + k[2]) / 2.0, (k[1] + k[3]) / 2.0))
    }

    /// Ký tự `i` nằm trong vùng dấu "Công văn đến" cùng trang (theo tâm khung chữ chứa nó).
    fn trong_dau(&self, i: usize) -> bool {
        !self.vung_dau.is_empty() && self.tam(i, i + 1).is_some_and(|(t, x, y)| self.vung_dau.iter().any(|(tv, v)| *tv == t && x >= v[0] && x <= v[2] && y >= v[1] && y <= v[3]))
    }

    /// Chọn 1 trong các chỗ khớp: có khung mô hình ước lượng → chỗ cùng trang, gần khung nhất; không thì trang sớm nhất,
    /// ưu tiên nửa trên trang; không có khung chữ thì chỗ đầu tiên.
    fn chon(&self, ds: Vec<(usize, usize)>, goi_y: Option<&VungOcr>) -> Option<(usize, usize)> {
        if let Some((g, (gx, gy))) = goi_y.and_then(|g| g.tam().map(|c| (g, c))) {
            let gan = ds.iter().filter_map(|d| self.tam(d.0, d.1).filter(|c| c.0 == g.trang).map(|(_, x, y)| (d, (x - gx).powi(2) + (y - gy).powi(2)))).min_by(|p, q| p.1.total_cmp(&q.1));
            if let Some((d, _)) = gan {
                return Some(*d);
            }
        }
        ds.iter().min_by_key(|d| self.tam(d.0, d.1).map_or((u32::MAX, 1), |(t, _, y)| (t, u32::from(y >= 0.5)))).copied()
    }

    pub fn moi(text: &str, tok: Vec<(usize, usize, f64)>, sym: Vec<(usize, usize, f64)>) -> Self {
        // Vị trí của Document AI tính trên văn bản gốc: không chuẩn hoá NFC (đổi độ dài), chỉ thay Ð (eth) → Đ
        let chu: Vec<char> = text.chars().map(|c| if c == 'Ð' { 'Đ' } else { c }).collect();
        let thuong_ = chu.iter().map(|c| thuong(*c)).collect();
        let (khoa, ix) = khoa_mo(&chu);
        Self { chu, tok, sym, hop: Vec::new(), trang_tok: Vec::new(), vung_dau: Vec::new(), thuong: thuong_, khoa, ix }
    }

    /// Vùng các đoạn chữ [a, b): khung các chữ giao đoạn (trên 1 trang), gộp theo dòng; không có khung → `None`.
    fn vung(&self, doan: &[(usize, usize)], gan_dung: bool) -> Option<VungOcr> {
        let (trang, hop) = self.hop_doan(doan)?;
        let khung: Vec<[u16; 4]> = gop_dong(&hop).into_iter().map(sang_phan_van).collect();
        (!khung.is_empty()).then_some(VungOcr { trang, khung, gan_dung, uoc_luong: false })
    }

    fn doan_chu(&self, a: usize, b: usize) -> String {
        self.chu[a.min(self.chu.len())..b.min(self.chu.len())].iter().collect()
    }

    /// Độ chắc các chữ (token) giao [a, b): thấp nhất / trung bình; không có → 0.
    fn do_chac_chu(&self, a: usize, b: usize, trung_binh: bool) -> f64 {
        let v: Vec<f64> = self.tok.iter().filter(|(x, y, _)| *x < b && *y > a).map(|t| t.2).collect();
        match (v.is_empty(), trung_binh) {
            (true, _) => 0.0,
            (false, true) => v.iter().sum::<f64>() / v.len() as f64,
            (false, false) => v.iter().copied().fold(f64::INFINITY, f64::min),
        }
    }

    /// Điểm đoạn khớp chặt [a, b): theo ký tự kém chắc nhất (symbol; không có symbol thì theo chữ).
    fn diem_chat(&self, a: usize, b: usize) -> Cham {
        let ky_tu = self.sym.iter().filter(|(x, y, _)| *x < b && *y > a).filter_map(|(x, y, c)| {
            let s = self.doan_chu(*x, *y);
            (!s.trim().is_empty()).then(|| (s.trim().to_string(), *c))
        });
        let (d, l) = match ky_tu.min_by(|p, q| p.1.total_cmp(&q.1)) {
            None => (0.85 + 0.15 * self.do_chac_chu(a, b, false), String::new()),
            Some((k, c)) if c < KY_TU_KHONG_CHAC => (0.5 + 0.3 * c, format!("OCR không chắc ký tự '{k}' ({})", so_thap_phan(c))),
            Some((k, c)) => (0.85 + 0.15 * c, format!("khớp OCR, ký tự kém chắc nhất '{k}' ({})", so_thap_phan(c))),
        };
        Cham::moi(d, l, vec![(a, b)], false)
    }

    /// Vị trí `i` nằm trong vùng nhiễu: ngay sau "Công văn đến", "Đến số", "Ký bởi"…, hoặc ngay sau chữ "trang" (số trang).
    fn la_nhieu(&self, i: usize) -> bool {
        let truoc: String = self.thuong[i.saturating_sub(CUA_SO_NHIEU)..i.min(self.thuong.len())].iter().collect();
        let truoc = truoc.split_whitespace().collect::<Vec<_>>().join(" ");
        NHIEU.iter().any(|n| truoc.contains(n)) || truoc.rsplit(' ').next().is_some_and(|t| t.trim_matches(|c: char| !c.is_alphanumeric()) == "trang") || self.trong_dau(i)
    }

    /// Có chuỗi `s` (chữ thường) bắt đầu tại `i`: vị trí sau chuỗi.
    fn co_chu(&self, i: usize, s: &str) -> Option<usize> {
        let mut j = i;
        for c in s.chars() {
            if self.thuong.get(j) != Some(&c) {
                return None;
            }
            j += 1;
        }
        Some(j)
    }

    fn bo_trang(&self, mut i: usize) -> usize {
        while self.chu.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        i
    }

    /// Số có `toi_thieu`..=`toi_da` chữ số tại `i` (không liền chữ số khác): (giá trị, vị trí sau số).
    fn so_tai(&self, i: usize, toi_thieu: usize, toi_da: usize) -> Option<(u32, usize)> {
        let mut j = i;
        while self.chu.get(j).is_some_and(char::is_ascii_digit) {
            j += 1;
        }
        let n = j - i;
        if n < toi_thieu || n > toi_da || (i > 0 && self.chu[i - 1].is_ascii_digit()) {
            return None;
        }
        Some((self.doan_chu(i, j).parse().ok()?, j))
    }

    /// Các ngày trên trang: (ngày, tháng, năm, đầu, cuối, dạng chữ "ngày … tháng … năm …").
    fn cac_ngay(&self) -> Vec<(u32, u32, u32, usize, usize, bool)> {
        let mut ra = Vec::new();
        for i in 0..self.chu.len() {
            if let Some(j) = self.co_chu(i, "ngày") {
                let f = || -> Option<(u32, u32, u32, usize)> {
                    let (d, j) = self.so_tai(self.bo_trang(j), 1, 2)?;
                    let j = self.co_chu(self.bo_trang(j), "tháng")?;
                    let (m, j) = self.so_tai(self.bo_trang(j), 1, 2)?;
                    let j = self.co_chu(self.bo_trang(j), "năm")?;
                    let (y, j) = self.so_tai(self.bo_trang(j), 4, 4)?;
                    Some((d, m, y, j))
                };
                if let Some((d, m, y, z)) = f() {
                    ra.push((d, m, y, i, z, true));
                    continue;
                }
            }
            let sep = |j: usize| self.chu.get(j).is_some_and(|c| matches!(c, '/' | '.' | '-')).then_some(j + 1);
            let f = || -> Option<(u32, u32, u32, usize)> {
                let (d, j) = self.so_tai(i, 1, 2)?;
                let (m, j) = self.so_tai(sep(j)?, 1, 2)?;
                let (y, j) = self.so_tai(sep(j)?, 4, 4)?;
                Some((d, m, y, j))
            };
            if let Some((d, m, y, z)) = f() {
                ra.push((d, m, y, i, z, false));
            }
        }
        ra
    }

    /// Ngày OCR đọc được ("ngày … tháng … năm …" đầu tiên ngoài vùng nhiễu) để gợi ý: (ngày, tháng, năm, đầu, cuối).
    fn ngay_goi_y(&self) -> Option<(u32, u32, u32, usize, usize)> {
        self.cac_ngay().into_iter().find(|n| n.5 && !self.la_nhieu(n.3)).map(|n| (n.0, n.1, n.2, n.3, n.4))
    }

    /// "Số: N/KH" OCR đọc được ở đầu trang, ngoài vùng nhiễu: (số, phần ký hiệu từ dấu `/` hoặc `-`, đoạn số, đoạn ký
    /// hiệu).
    fn so_goi_y(&self) -> Option<GoiYSo> {
        let het = self.chu.len().min(DAU_TRANG);
        (0..het).find_map(|i| {
            let j = self.co_chu(i, "số")?;
            if i > 0 && self.chu[i - 1].is_alphanumeric() || self.la_nhieu(i) {
                return None;
            }
            let j = self.bo_trang(j);
            if self.chu.get(j) != Some(&':') {
                return None;
            }
            let a = self.bo_trang(j + 1);
            if !self.chu.get(a).is_some_and(char::is_ascii_digit) {
                return None;
            }
            let mut z = a;
            while self.chu.get(z).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, 'Đ' | 'đ')) {
                z += 1;
            }
            let k = self.bo_trang(z);
            let mut e = k;
            if self.chu.get(k).is_some_and(|c| matches!(c, '/' | '-')) {
                while self.chu.get(e).is_some_and(|c| !c.is_whitespace() && !matches!(c, ',' | ';')) {
                    e += 1;
                }
            }
            Some(GoiYSo { so: self.doan_chu(a, z), kh: self.doan_chu(k, e), doan_so: (a, z), doan_kh: (k, e) })
        })
    }

    /// Lần xuất hiện của `v` (chữ thường, không khoảng trắng) không liền chữ / số khác; `bo_nhieu`: bỏ vùng nhiễu.
    fn tim_rieng(&self, v: &[char], bo_nhieu: bool) -> Vec<(usize, usize)> {
        if v.is_empty() || v.len() > self.thuong.len() {
            return vec![];
        }
        let la_ma = |c: &char| c.is_alphanumeric();
        (0..=self.thuong.len() - v.len())
            .filter_map(|i| {
                let z = i + v.len();
                let khop = self.thuong[i..z] == *v && !(i > 0 && la_ma(&self.chu[i - 1])) && !self.chu.get(z).is_some_and(la_ma);
                (khop && !(bo_nhieu && self.la_nhieu(i))).then_some((i, z))
            })
            .collect()
    }

    /// Lần xuất hiện của `v` (chữ thường, không khoảng trắng) trong văn bản đã bỏ khoảng trắng; `bo_nhieu`: bỏ vùng nhiễu.
    fn tim_lien(&self, v: &[char], bo_nhieu: bool) -> Vec<(usize, usize)> {
        let ix: Vec<usize> = (0..self.chu.len()).filter(|&i| !self.chu[i].is_whitespace()).collect();
        if v.is_empty() || v.len() > ix.len() {
            return vec![];
        }
        (0..=ix.len() - v.len()).filter_map(|p| (v.iter().enumerate().all(|(k, c)| self.thuong[ix[p + k]] == *c) && !(bo_nhieu && self.la_nhieu(ix[p]))).then(|| (ix[p], ix[p + v.len() - 1] + 1))).collect()
    }
}

/// "Số: N/KH" OCR đọc được.
#[derive(Debug, Clone, PartialEq)]
struct GoiYSo {
    so: String,
    kh: String,
    doan_so: (usize, usize),
    doan_kh: (usize, usize),
}

/// 0,37 (dấu phẩy thập phân).
fn so_thap_phan(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}

fn thuong_lien(s: &str) -> Vec<char> {
    nfc(s).into_iter().filter(|c| !c.is_whitespace()).map(thuong).collect()
}

/// Khớp chặt [a, b) của giá trị `v`: điểm theo ký tự; khác hoa/thường thì tối đa `TRAN_KHAC_HOA` kèm chữ OCR.
fn diem_khop(o: &VanBanOcr, a: usize, b: usize, v: &str) -> Cham {
    let mut c = o.diem_chat(a, b);
    let goc: String = o.chu[a..b].iter().filter(|c| !c.is_whitespace()).collect();
    let v: String = nfc(v).into_iter().filter(|c| !c.is_whitespace()).collect();
    if goc != v && c.diem > TRAN_KHAC_HOA {
        c.diem = TRAN_KHAC_HOA;
        c.ly_do = format!("OCR đọc: {goc} (khác hoa/thường)");
    }
    c
}

/// Không thấy giá trị: gợi ý giá trị cùng dạng OCR đọc được (kèm vùng, gần đúng); `chi_trong_nhieu`: giá trị chỉ có trong
/// dấu công văn đến / chữ ký số.
fn khong_thay(goi_y: Option<(String, Vec<(usize, usize)>)>, chi_trong_nhieu: bool) -> Cham {
    match goi_y.filter(|g| !g.0.is_empty()) {
        Some((g, doan)) => Cham::moi(DIEM_KHONG_THAY, format!("OCR đọc: {g}"), doan, true),
        None if chi_trong_nhieu => Cham::moi(DIEM_KHONG_THAY, "OCR chỉ thấy giá trị này trong dấu công văn đến / chữ ký số", vec![], false),
        None => Cham::moi(DIEM_KHONG_THAY, "OCR không thấy giá trị này", vec![], false),
    }
}

fn cham_so(o: &VanBanOcr, v: &str, goi_y: Option<&VungOcr>) -> Cham {
    let k = thuong_lien(v);
    let m = o.chon(o.tim_rieng(&k, true), goi_y);
    let s = o.so_goi_y();
    if let Some(g) = &s {
        if thuong_lien(&g.so) != k && !m.is_some_and(|(a, _)| a < DAU_TRANG) {
            return khong_thay(Some((g.so.clone(), vec![g.doan_so])), false);
        }
    }
    match m {
        Some((a, b)) => diem_khop(o, a, b, v),
        None => khong_thay(s.map(|g| (g.so, vec![g.doan_so])), !o.tim_rieng(&k, false).is_empty()),
    }
}

fn cham_ky_hieu(o: &VanBanOcr, v: &str, ca_so: bool, goi_y: Option<&VungOcr>) -> Cham {
    let k = thuong_lien(v);
    match o.chon(o.tim_lien(&k, true), goi_y) {
        Some((a, b)) => diem_khop(o, a, b, v),
        None => khong_thay(o.so_goi_y().map(|g| if ca_so { (format!("{}{}", g.so, g.kh), vec![(g.doan_so.0, g.doan_kh.1.max(g.doan_so.1))]) } else { (g.kh, vec![g.doan_kh]) }), !o.tim_lien(&k, false).is_empty()),
    }
}

fn cham_ngay(o: &VanBanOcr, v: &str, khung: Option<&VungOcr>) -> Cham {
    let p: Vec<u32> = v.split('/').filter_map(|x| x.trim().parse().ok()).collect();
    if p.is_empty() || p.len() != v.split('/').count() {
        return Cham::moi(DIEM_KHONG_THAY, "OCR không thấy giá trị này", vec![], false);
    }
    let goi_y = o.ngay_goi_y();
    let chu_goi_y = goi_y.map(|(d, m, y, a, b)| (format!("{d:02}/{m:02}/{y}"), vec![(a, b)]));
    let ngay = o.cac_ngay();
    match p.as_slice() {
        [d, m, y] => match o.chon(ngay.iter().filter(|n| (n.0, n.1, n.2) == (*d, *m, *y) && !o.la_nhieu(n.3)).map(|n| (n.3, n.4)).collect(), khung) {
            Some((a, b)) => o.diem_chat(a, b),
            None => khong_thay(chu_goi_y, ngay.iter().any(|n| (n.0, n.1, n.2) == (*d, *m, *y))),
        },
        [.., y] if goi_y.is_some_and(|g| g.2 == *y) => {
            let (g, doan) = chu_goi_y.unwrap_or_default();
            Cham::moi(DIEM_KHONG_THAY, format!("Thiếu ngày/tháng, OCR đọc: {g}"), doan, true)
        }
        [m, y] => {
            // "tháng 06 năm 2020" hoặc "06/2020"
            let thay = (0..o.chu.len()).find_map(|i| {
                if let Some(j) = o.co_chu(i, "tháng") {
                    if let Some((mm, j)) = o.so_tai(o.bo_trang(j), 1, 2) {
                        if let Some(j) = o.co_chu(o.bo_trang(j), "năm") {
                            if let Some((yy, z)) = o.so_tai(o.bo_trang(j), 4, 4) {
                                if (mm, yy) == (*m, *y) {
                                    return Some((i, z));
                                }
                            }
                        }
                    }
                }
                let (mm, j) = o.so_tai(i, 1, 2)?;
                let j = o.chu.get(j).is_some_and(|c| matches!(c, '/' | '.' | '-')).then_some(j + 1)?;
                let (yy, z) = o.so_tai(j, 4, 4)?;
                ((mm, yy) == (*m, *y) && !o.chu.get(z).is_some_and(char::is_ascii_digit)).then_some((i, z))
            });
            match thay {
                Some((a, b)) if !o.la_nhieu(a) => o.diem_chat(a, b),
                t => khong_thay(chu_goi_y, t.is_some()),
            }
        }
        [y] => {
            let thay = |bo_nhieu: bool| (0..o.chu.len()).find_map(|i| o.so_tai(i, 4, 4).filter(|(yy, z)| yy == y && !o.chu.get(*z).is_some_and(char::is_ascii_digit) && !(bo_nhieu && o.la_nhieu(i))).map(|(_, z)| (i, z)));
            thay(true).map_or_else(|| khong_thay(chu_goi_y, thay(false).is_some()), |(a, b)| o.diem_chat(a, b))
        }
        _ => khong_thay(chu_goi_y, false),
    }
}

/// Tên loại văn bản (sau "02: ") in trên trang — lần xuất hiện đầu tiên (thường là tên văn bản ở đầu, "QUYẾT ĐỊNH").
fn cham_loai(o: &VanBanOcr, v: &str) -> Option<Cham> {
    let ten = v.split_once(':').map_or(v, |(_, t)| t).trim();
    if ten.is_empty() || loai_khong_in(v) {
        return None;
    }
    let (k, _) = khoa_mo(&nfc(ten));
    let p = (0..(o.khoa.len() + 1).saturating_sub(k.len())).find(|&p| o.khoa[p..p + k.len()] == k[..]);
    Some(match p {
        Some(p) if !k.is_empty() => {
            let (a, b) = (o.ix[p], o.ix[p + k.len() - 1] + 1);
            Cham::moi(0.85 + 0.15 * o.do_chac_chu(a, b, false), String::new(), vec![(a, b)], false)
        }
        _ => Cham::moi(DIEM_KHONG_THAY_LOAI, "OCR không thấy tên loại văn bản", vec![], false),
    })
}

/// Các khối khớp (vị trí trong `a`, vị trí trong `b`, độ dài) như `difflib.SequenceMatcher(None, a, b, autojunk=False)
/// .get_matching_blocks()`: khối dài nhất trước rồi chia đôi hai bên; khối liền nhau gộp lại; theo thứ tự tăng.
fn khoi_khop(a: &[char], b: &[char]) -> Vec<(usize, usize, usize)> {
    use std::collections::HashMap;
    let mut b2j: HashMap<char, Vec<usize>> = HashMap::new();
    for (j, c) in b.iter().enumerate() {
        b2j.entry(*c).or_default().push(j);
    }
    let dai_nhat = |alo: usize, ahi: usize, blo: usize, bhi: usize| {
        let (mut bi, mut bj, mut bk) = (alo, blo, 0);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut moi = HashMap::new();
            for &j in b2j.get(&a[i]).map(Vec::as_slice).unwrap_or_default() {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                let k = j.checked_sub(1).and_then(|x| j2len.get(&x)).copied().unwrap_or(0) + 1;
                moi.insert(j, k);
                if k > bk {
                    (bi, bj, bk) = (i + 1 - k, j + 1 - k, k);
                }
            }
            j2len = moi;
        }
        (bi, bj, bk)
    };
    let mut hang = vec![(0, a.len(), 0, b.len())];
    let mut khoi = Vec::new();
    while let Some((alo, ahi, blo, bhi)) = hang.pop() {
        let (i, j, k) = dai_nhat(alo, ahi, blo, bhi);
        if k > 0 {
            khoi.push((i, j, k));
            if alo < i && blo < j {
                hang.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                hang.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    khoi.sort_unstable();
    let mut gop: Vec<(usize, usize, usize)> = Vec::new();
    for (i, j, k) in khoi {
        match gop.last_mut() {
            Some(t) if t.0 + t.2 == i && t.1 + t.2 == j => t.2 += k,
            _ => gop.push((i, j, k)),
        }
    }
    gop
}

/// Các dạng viết của giá trị trường dài: nguyên văn + thay cụm đầy đủ bằng viết tắt (mọi tổ hợp, tối đa 6 cụm).
fn bien_the(t: &Truong, v: &str) -> Vec<String> {
    let mut ra = vec![v.to_string()];
    if t.bien.contains("trich_yeu") || t.bien.contains("noi_dung") {
        return ra;
    }
    let tu_ds = t.danh_sach.iter().filter_map(|d| d.split_once("=>")).map(|(a, b)| (a.trim().to_string(), b.trim().to_string()));
    let mut cap: Vec<(String, String)> = tu_ds.chain(VIET_TAT.iter().map(|(a, b)| (a.to_string(), b.to_string()))).filter(|(a, b)| !a.is_empty() && !b.is_empty()).collect();
    let thuong_v = v.to_lowercase();
    cap.retain(|(_, dai)| thuong_v.contains(&dai.to_lowercase()));
    cap.dedup_by(|x, y| x.1.to_lowercase() == y.1.to_lowercase());
    cap.truncate(6);
    for mask in 1..(1u32 << cap.len()) {
        let mut w = v.to_string();
        for (k, (ngan, dai)) in cap.iter().enumerate() {
            if mask & (1 << k) != 0 {
                if let Some(p) = w.to_lowercase().find(&dai.to_lowercase()) {
                    // Chữ thường cùng độ dài byte với chữ gốc ở tiếng Việt / ASCII: thay theo vị trí tìm được
                    if w.is_char_boundary(p) && w.is_char_boundary(p + dai.len()) && w.len() == w.to_lowercase().len() {
                        w.replace_range(p..p + dai.len(), ngan);
                    }
                }
            }
        }
        if !ra.contains(&w) {
            ra.push(w);
        }
    }
    ra
}

fn cham_dai(o: &VanBanOcr, t: &Truong, v: &str) -> Cham {
    let mut tot: Option<(f64, Vec<(usize, usize, usize)>)> = None;
    for b in bien_the(t, v) {
        let (k, _) = khoa_mo(&nfc(&b));
        if k.is_empty() {
            continue;
        }
        let bl: Vec<_> = khoi_khop(&k, &o.khoa).into_iter().filter(|x| x.2 >= 3).collect();
        let c = bl.iter().map(|x| x.2).sum::<usize>() as f64 / k.len() as f64;
        if tot.as_ref().is_none_or(|(c0, _)| c > *c0) {
            tot = Some((c, bl));
        }
    }
    let Some((c, bl)) = tot.filter(|(_, bl)| !bl.is_empty()) else {
        return Cham::moi(DIEM_KHONG_THAY_DAI, "OCR không thấy giá trị này", vec![], false);
    };
    let doan: Vec<(usize, usize)> = bl.iter().map(|x| (o.ix[x.1], o.ix[x.1 + x.2 - 1] + 1)).collect();
    let doan = cum_dau_tien(o, doan, v.chars().count());
    let tb = doan.iter().map(|(a, b)| o.do_chac_chu(*a, *b, true)).sum::<f64>() / doan.len() as f64;
    if c >= PHU_DAT {
        return Cham::moi(0.85 + 0.15 * tb, format!("khớp OCR {:.0}%, độ chắc trung bình {}", c * 100.0, so_thap_phan(tb)), doan, false);
    }
    let (dau, cuoi) = (doan[0].0, doan[doan.len() - 1].1);
    let chu = o.doan_chu(dau, cuoi).split_whitespace().collect::<Vec<_>>().join(" ");
    let ngan: String = chu.chars().take(90).collect();
    let ngan = if ngan.len() < chu.len() { format!("{ngan}…") } else { ngan };
    Cham::moi(0.85 * c, format!("OCR chỉ khớp {:.0}% · OCR đọc: {ngan}", c * 100.0), doan, true)
}

/// Các đoạn khớp của 1 giá trị dài có thể rải ở nhiều trang (vd tên người ký lặp ở mỗi trang) hoặc rải rác trong 1
/// trang: chỉ giữ 1 cụm — trang sớm nhất có độ phủ ≥ 80% trang phủ nhiều nhất, quanh đoạn dài nhất của trang đó, các
/// đoạn cách nó không quá ~1,5 lần độ dài giá trị (theo vị trí trong văn bản OCR). Giữ đoạn không có khung chữ khi cả
/// cụm không có trang.
fn cum_dau_tien(o: &VanBanOcr, doan: Vec<(usize, usize)>, dai: usize) -> Vec<(usize, usize)> {
    let trang: Vec<Option<u32>> = doan.iter().map(|d| o.tam(d.0, d.1).map(|t| t.0)).collect();
    let mut phu: std::collections::BTreeMap<u32, usize> = Default::default();
    for (d, t) in doan.iter().zip(&trang) {
        if let Some(t) = t {
            *phu.entry(*t).or_default() += d.1 - d.0;
        }
    }
    let Some(&max) = phu.values().max() else { return doan };
    let Some(&tr) = phu.iter().find(|(_, c)| **c * 10 >= max * 8).map(|(t, _)| t) else { return doan };
    let cung: Vec<(usize, usize)> = doan.iter().zip(&trang).filter(|(_, t)| **t == Some(tr)).map(|(d, _)| *d).collect();
    let Some(&neo) = cung.iter().max_by_key(|d| d.1 - d.0) else { return doan };
    let xa = dai * 3 / 2 + 8;
    let mut kq: Vec<(usize, usize)> = cung.into_iter().filter(|d| d.0 + xa >= neo.0 && d.1 <= neo.1 + xa).collect();
    kq.sort();
    kq
}

/// Đối chiếu 1 ô với 1 dạng giá trị; `None` = không đối chiếu (ô trống, trường trang cuối, trường danh sách khác loại
/// văn bản).
fn cham_o(o: &VanBanOcr, t: &Truong, v: &str, goi_y: Option<&VungOcr>) -> Option<Cham> {
    let v = v.trim();
    if v.is_empty() || t.lay_trang() == LayTrang::Cuoi {
        return None;
    }
    Some(match (t.chuan_hoa, t.bien.as_str()) {
        (ChuanHoa::Ngay, _) => cham_ngay(o, v, goi_y),
        (ChuanHoa::DanhSach, b) if b.starts_with("loai") => return cham_loai(o, v),
        (ChuanHoa::DanhSach, _) => return None,
        (_, "so") => cham_so(o, v, goi_y),
        (_, "ky_hieu") => cham_ky_hieu(o, v, false, goi_y),
        (_, b) if b.contains("ky_hieu") => cham_ky_hieu(o, v, true, goi_y),
        _ => cham_dai(o, t, v),
    })
}

/// Đối chiếu 1 ô bằng giá trị đã chuẩn hoá và giá trị gốc mô hình trả (chữ như in trên văn bản), lấy điểm cao hơn. Ô đã
/// chuẩn hoá thành trống (vd không thuộc danh sách) thì không đối chiếu.
fn cham_tot(o: &VanBanOcr, t: &Truong, chuan: &str, goc: &str, goi_y: Option<&VungOcr>) -> Option<Cham> {
    let a = cham_o(o, t, chuan, goi_y)?;
    let goc = goc.trim();
    if goc.is_empty() || goc == chuan.trim() || t.chuan_hoa == ChuanHoa::Ngay {
        return Some(a);
    }
    Some(match cham_o(o, t, goc, goi_y) {
        Some(b) if b.diem > a.diem => b,
        _ => a,
    })
}

/// Điểm OCR và vùng từng ô (cùng thứ tự `loai.truong`). `goc`: giá trị mô hình trả trước chuẩn hoá (trống = không có);
/// `goi_y`: khung mô hình tự ước lượng (chọn chỗ khớp gần nhất khi có nhiều chỗ).
pub fn cham(loai: &LoaiTaiLieu, gia_tri: &[String], goc: &[String], goi_y: &[Option<VungOcr>], o: &VanBanOcr) -> Vec<Option<(DiemO, Option<VungOcr>)>> {
    loai.truong
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let c = cham_tot(o, t, gia_tri.get(i).map_or("", String::as_str), goc.get(i).map_or("", String::as_str), goi_y.get(i).and_then(Option::as_ref))?;
            let vung = o.vung(&c.doan, c.gan_dung);
            Some((DiemO { diem: (c.diem * 100.0).round().clamp(0.0, 100.0) as u8, ly_do: c.ly_do }, vung))
        })
        .collect()
}

/// Lời báo đối chiếu OCR lỗi (ghi chú ô, cảnh báo dòng).
pub fn loi_ocr(e: &str) -> String {
    format!("Không đối chiếu được OCR: {e}")
}

/// Giá trị gốc mô hình trả (trước chuẩn hoá) từ câu trả lời thô đầu tiên; không đọc được → trống.
fn gia_tri_goc(kq: &KetQua, loai: &LoaiTaiLieu) -> Vec<String> {
    let bien: Vec<&str> = loai.truong.iter().map(|t| t.bien.as_str()).collect();
    match kq.tho.first().and_then(|(_, tl)| super::doc_json::doc_khop(tl, &bien)) {
        Some(m) => bien.iter().map(|b| super::doc_json::chuoi(&m, b)).collect(),
        None => vec![String::new(); bien.len()],
    }
}

/// Gộp kết quả OCR vào kết quả đọc 1 file (điểm + vùng). Ô OCR có khung (khớp chặt hoặc gần đúng) lấy khung OCR, không
/// thì giữ khung mô hình ước lượng. OCR lỗi: giữ nguyên giá trị / điểm / khung từ nguồn khác, ghi lý do vào ghi chú các ô
/// có điểm và cảnh báo của dòng.
pub fn ap_dung(kq: &mut KetQua, loai: &LoaiTaiLieu, ocr: Result<VanBanOcr, String>) {
    match ocr {
        Ok(o) => {
            let ds = cham(loai, &kq.gia_tri, &gia_tri_goc(kq, loai), &kq.vung, &o);
            let diem: Vec<Option<DiemO>> = ds.iter().map(|x| x.as_ref().map(|x| x.0.clone())).collect();
            super::diem_tin_cay::gop_ocr(&mut kq.diem, &diem);
            kq.vung = ds.into_iter().enumerate().map(|(i, x)| x.and_then(|x| x.1).or_else(|| kq.vung.get(i).cloned().flatten())).collect();
        }
        Err(e) => {
            let l = loi_ocr(&e);
            super::diem_tin_cay::ghi_loi_ocr(&mut kq.diem, &l);
            kq.canh_bao_ocr = Some(l);
        }
    }
}

/// Vùng theo biến (lưu cùng bản ghi kết quả): chỉ ô có vùng.
pub fn vung_theo_bien(loai: &LoaiTaiLieu, vung: &[Option<VungOcr>]) -> std::collections::BTreeMap<String, VungOcr> {
    loai.truong.iter().zip(vung).filter_map(|(t, v)| v.clone().map(|v| (t.bien.clone(), v))).collect()
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::Truong;
    use super::*;

    /// Văn bản OCR giả: mỗi ký tự không phải khoảng trắng là 1 symbol độ chắc 0,99 (trừ các ký tự trong `yeu`), mỗi từ là
    /// 1 token độ chắc 0,95.
    fn ocr(text: &str, yeu: &[(usize, f64)]) -> VanBanOcr {
        let chu: Vec<char> = text.chars().collect();
        let sym = (0..chu.len()).filter(|&i| !chu[i].is_whitespace()).map(|i| (i, i + 1, yeu.iter().find(|y| y.0 == i).map_or(0.99, |y| y.1))).collect();
        let mut tok = Vec::new();
        let mut i = 0;
        while i < chu.len() {
            if chu[i].is_whitespace() {
                i += 1;
                continue;
            }
            let a = i;
            while i < chu.len() && !chu[i].is_whitespace() {
                i += 1;
            }
            tok.push((a, i, 0.95));
        }
        VanBanOcr::moi(text, tok, sym)
    }

    fn vi_tri(text: &str, tim: &str) -> usize {
        text[..text.find(tim).unwrap()].chars().count()
    }

    fn truong(bien: &str, ch: ChuanHoa) -> Truong {
        let mut t = Truong::moi(bien, bien, ch, false);
        t.bien = bien.into();
        t
    }

    const VB: &str = "UBND TỈNH QUẢNG NINH\nBAN QUẢN LÝ KHU KINH TẾ\nSố: 236/TTr-BQLKKT\nCỘNG HOÀ XÃ HỘI CHỦ NGHĨA VIỆT NAM\nQuảng Ninh, ngày 10 tháng 02 năm 2020\nTỜ TRÌNH\nVề việc thẩm định và phê duyệt nhiệm vụ quy hoạch phân khu";

    #[test]
    fn ghep_token_symbol_tu_phan_hoi_document_ai() {
        let v = serde_json::json!({ "document": { "text": "Số: 76a\n", "pages": [{
            "tokens": [{ "layout": { "textAnchor": { "textSegments": [{ "endIndex": "3" }] }, "confidence": 0.98 } },
                       { "layout": { "textAnchor": { "textSegments": [{ "startIndex": "4", "endIndex": "8" }] }, "confidence": 0.6 } }],
            "symbols": [{ "layout": { "textAnchor": { "textSegments": [{ "startIndex": 6, "endIndex": 7 }] }, "confidence": 0.37 } }]
        }] } });
        let o = VanBanOcr::tu_phan_hoi(&v, &[1]).unwrap();
        assert_eq!(o.chu.iter().collect::<String>(), "Số: 76a\n");
        assert_eq!(o.tok, vec![(0, 3, 0.98), (4, 8, 0.6)], "startIndex thiếu = 0; chỉ số dạng chuỗi hoặc số");
        assert_eq!(o.sym, vec![(6, 7, 0.37)]);
        assert_eq!(o.doan_chu(4, 7), "76a");
        assert!(VanBanOcr::tu_phan_hoi(&serde_json::json!({ "error": 1 }), &[1]).is_err());
        assert_eq!(VanBanOcr::tu_phan_hoi(&serde_json::json!({ "document": {} }), &[1]).unwrap().chu.len(), 0, "trang trắng: văn bản rỗng");
    }

    #[test]
    fn so_ky_hieu_ngay_khop_chat() {
        let o = ocr(VB, &[]);
        assert_eq!(cham_so(&o, "236", None).dl().0, 0.85 + 0.15 * 0.99);
        assert_eq!(cham_ky_hieu(&o, "/TTr-BQLKKT", false, None).dl().0, 0.85 + 0.15 * 0.99);
        assert_eq!(cham_ky_hieu(&o, "236/TTr - BQLKKT", true, None).dl().0, 0.85 + 0.15 * 0.99, "bỏ khoảng trắng hai bên");
        assert_eq!(cham_ngay(&o, "10/02/2020", None).dl().0, 0.85 + 0.15 * 0.99);
        // Khác hoa/thường: vàng, kèm chữ OCR
        assert_eq!(cham_ky_hieu(&o, "/TTR-BQLKKT", false, None).dl(), (TRAN_KHAC_HOA, "OCR đọc: /TTr-BQLKKT (khác hoa/thường)".into()));
        // Đ / D phân biệt
        let o2 = ocr("Số: 117/2019/HĐ-TVLNV", &[]);
        assert_eq!(cham_ky_hieu(&o2, "/HD-TVLNV", false, None).dl(), (DIEM_KHONG_THAY, "OCR đọc: /2019/HĐ-TVLNV".into()));
        assert_eq!(cham_so(&o2, "117/2019", None).dl().0, 0.85 + 0.15 * 0.99);
    }

    #[test]
    fn khong_thay_thi_goi_y_gia_tri_ocr_doc() {
        let o = ocr(VB, &[]);
        assert_eq!(cham_so(&o, "286", None).dl(), (DIEM_KHONG_THAY, "OCR đọc: 236".into()));
        assert_eq!(cham_ngay(&o, "2020", None).dl(), (DIEM_KHONG_THAY, "Thiếu ngày/tháng, OCR đọc: 10/02/2020".into()));
        assert_eq!(cham_ngay(&o, "12/02/2020", None).dl(), (DIEM_KHONG_THAY, "OCR đọc: 10/02/2020".into()));
        let trong = ocr("BÁO CÁO TỔNG HỢP", &[]);
        assert_eq!(cham_so(&trong, "12", None).dl(), (DIEM_KHONG_THAY, "OCR không thấy giá trị này".into()));
        assert_eq!(cham_ngay(&trong, "06/2020", None).dl(), (DIEM_KHONG_THAY, "OCR không thấy giá trị này".into()));
        // mm/yyyy và yyyy khớp khi OCR không có ngày đủ
        let o3 = ocr("Hạ Long, tháng 6 năm 2020\nThuyết minh 09/2020", &[]);
        assert!(cham_ngay(&o3, "06/2020", None).dl().0 > 0.98);
        assert!(cham_ngay(&o3, "09/2020", None).dl().0 > 0.98);
        assert!(cham_ngay(&o3, "2020", None).dl().0 > 0.98);
    }

    #[test]
    fn ky_tu_ocr_khong_chac_ha_diem() {
        let t = "Số: 762/QĐ-UBND";
        let o = ocr(t, &[(vi_tri(t, "2/"), 0.37)]);
        let (d, l) = cham_so(&o, "762", None).dl();
        assert!((d - (0.5 + 0.3 * 0.37)).abs() < 1e-9, "{d}");
        assert_eq!(l, "OCR không chắc ký tự '2' (0,37)");
        assert_eq!(cham(&LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen)] }, &["762".into()], &[], &[], &o)[0].as_ref().unwrap().0.diem, 61);
        // Ký tự 0,63: vẫn khớp, điểm theo ký tự kém chắc nhất
        let o = ocr(t, &[(vi_tri(t, "6"), 0.63)]);
        let (d, l) = cham_so(&o, "762", None).dl();
        assert!((d - (0.85 + 0.15 * 0.63)).abs() < 1e-9);
        assert_eq!(l, "khớp OCR, ký tự kém chắc nhất '6' (0,63)");
    }

    #[test]
    fn loc_nhieu_dau_cong_van_den_va_chu_ky_so() {
        // Dấu "Công văn đến" và chữ ký số không làm gợi ý "OCR đọc", cũng không xác nhận giá trị
        let t = "CÔNG VĂN ĐẾN\nSố: 901\nNgày: 12/02/2020\nBAN QUẢN LÝ\nBÁO CÁO\nKý bởi: Ban Quản lý\nThời gian ký: 10.02.2020 15:30";
        let o = ocr(t, &[]);
        assert_eq!(o.so_goi_y().map(|g| (g.so, g.kh)), None::<(String, String)>);
        assert_eq!(cham_so(&o, "901", None).dl(), (DIEM_KHONG_THAY, "OCR chỉ thấy giá trị này trong dấu công văn đến / chữ ký số".into()), "số của dấu đến không xác nhận ô Số");
        assert_eq!(cham_ngay(&o, "10/02/2020", None).dl().0, DIEM_KHONG_THAY, "ngày ký số không xác nhận ngày văn bản");
        assert_eq!(cham_ngay(&o, "12/02/2020", None).dl().0, DIEM_KHONG_THAY);
        // Số trang
        let o = ocr("Trang 2/3\nSố: 15/BC-UBND", &[]);
        assert_eq!(o.so_goi_y().map(|g| (g.so, g.kh)), Some(("15".into(), "/BC-UBND".into())));
        // "Số" thật đứng sau dấu đến vẫn được gợi ý
        let o = ocr("CÔNG VĂN ĐẾN Số: 901\nUỶ BAN NHÂN DÂN TỈNH QUẢNG NINH BAN QUẢN LÝ KHU KINH TẾ QUẢNG NINH\nSố: 1155/BQLKKT-NV2", &[]);
        assert_eq!(o.so_goi_y().map(|g| (g.so, g.kh)), Some(("1155".into(), "/BQLKKT-NV2".into())));
    }

    #[test]
    fn truong_dai_khop_mo_theo_do_phu() {
        let o = ocr(VB, &[]);
        let ty = truong("trich_yeu", ChuanHoa::GiuNguyen);
        let (d, _) = cham_dai(&o, &ty, "Về việc thẩm định và phê duyệt nhiệm vụ quy hoạch phân khu").dl();
        assert!((d - (0.85 + 0.15 * 0.95)).abs() < 1e-9, "phủ 100%: 0,85 + 0,15 × độ chắc trung bình");
        let (d, l) = cham_dai(&o, &ty, "Về việc thẩm định và phê duyệt nhiệm vụ thiết kế đô thị").dl();
        assert!(d < 0.8, "{d}");
        assert!(l.starts_with("OCR chỉ khớp ") && l.contains("OCR đọc: Về việc thẩm định"), "{l}");
        assert_eq!(cham_dai(&o, &ty, "xyz").dl(), (DIEM_KHONG_THAY_DAI, "OCR không thấy giá trị này".into()));
        // Dấu thanh kiểu cũ / mới coi như nhau
        assert!(cham_dai(&o, &ty, "Cộng hòa xã hội chủ nghĩa Việt Nam").dl().0 > 0.97);
    }

    #[test]
    fn co_quan_thu_dang_viet_tat() {
        let o = ocr(VB, &[]);
        let mut tg = truong("tac_gia", ChuanHoa::VietHoaTheoDanhSach);
        tg.danh_sach = vec!["KKT => Khu kinh tế".into()];
        let v = "Ủy ban nhân dân tỉnh Quảng Ninh";
        assert!(cham_dai(&o, &tg, v).dl().0 > 0.97, "UBND trên văn bản = Ủy ban nhân dân");
        assert!(bien_the(&tg, "Ban Quản lý Khu kinh tế").contains(&"Ban Quản lý KKT".to_string()));
        // Trích yếu không thử viết tắt (mẫu yêu cầu giữ nguyên)
        assert_eq!(bien_the(&truong("trich_yeu", ChuanHoa::GiuNguyen), v), vec![v.to_string()]);
        assert!(cham_dai(&o, &truong("trich_yeu", ChuanHoa::GiuNguyen), v).dl().0 < 0.85);
    }

    /// Phép biến đổi 2×3 dạng `pages[].transforms` của Document AI (số thực 64 bit, base64).
    fn bien_doi(m: [f64; 6]) -> Value {
        use base64::Engine;
        let b: Vec<u8> = m.iter().flat_map(|x| x.to_le_bytes()).collect();
        serde_json::json!({ "rows": 2, "cols": 3, "type": 6, "data": base64::engine::general_purpose::STANDARD.encode(b) })
    }

    fn gan(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn quy_doi_toa_do_trang_xoay_90_180_270() {
        // Trang hiển thị ngang 200 × 100 px; Document AI xoay đứng lại rồi trả toạ độ theo ảnh đã xoay
        let qd = |m: [f64; 6], rong: f64, cao: f64| QuyDoi::moi(rong, cao, &[ma_tran(&bien_doi(m)).unwrap()]);
        // 90°: x' = y, y' = 200 − x (ảnh 100 × 200) — đúng dạng Document AI trả cho trang PDF /Rotate 90
        let q = qd([0.0, 1.0, 0.0, -1.0, 0.0, 200.0], 100.0, 200.0);
        assert!(gan(q.diem(0.2, 0.1), (0.9, 0.2)), "{:?}", q.diem(0.2, 0.1));
        // 180°: x' = 200 − x, y' = 100 − y (ảnh 200 × 100)
        let q = qd([-1.0, 0.0, 200.0, 0.0, -1.0, 100.0], 200.0, 100.0);
        assert!(gan(q.diem(0.1, 0.2), (0.9, 0.8)));
        // 270°: x' = 100 − y, y' = x (ảnh 100 × 200)
        let q = qd([0.0, -1.0, 100.0, 1.0, 0.0, 0.0], 100.0, 200.0);
        assert!(gan(q.diem(0.2, 0.1), (0.1, 0.8)), "{:?}", q.diem(0.2, 0.1));
        // Không có phép biến đổi: giữ nguyên
        assert_eq!(QuyDoi::moi(100.0, 200.0, &[]).diem(0.3, 0.4), (0.3, 0.4));
        // Khung bao sau xoay 90°: chữ nằm ngang trên ảnh đứng → nằm dọc trên trang ngang
        let q = qd([0.0, 1.0, 0.0, -1.0, 0.0, 200.0], 100.0, 200.0);
        let k = q.khung(&[(0.1, 0.1), (0.5, 0.1), (0.5, 0.15), (0.1, 0.15)]).unwrap();
        assert!((k[0] - 0.85).abs() < 1e-3 && (k[1] - 0.1).abs() < 1e-3 && (k[2] - 0.9).abs() < 1e-3 && (k[3] - 0.5).abs() < 1e-3, "{k:?}");
    }

    #[test]
    fn quy_doi_theo_phan_hoi_that_trang_rotate_90() {
        // Số liệu đo thật: trang A4 đặt /Rotate 90 (hiển thị ngang); Document AI trả ảnh đứng 1690 × 2367 px kèm phép xoay
        let v = serde_json::json!({ "document": { "text": "UỶ BAN", "pages": [{
            "dimension": { "width": 1690, "height": 2367, "unit": "pixels" },
            "transforms": [bien_doi([-0.0002824282298481735, 0.9999999601171466, 0.6684549715637331, -0.9999999601171466, -0.0002824282298481735, 2367.4768667590624])],
            "tokens": [{ "layout": { "textAnchor": { "textSegments": [{ "endIndex": "3" }] }, "confidence": 0.9,
                "boundingPoly": { "normalizedVertices": [{ "x": 0.16272189, "y": 0.061681453 }, { "x": 0.1923077, "y": 0.061681453 }, { "x": 0.1923077, "y": 0.076045625 }, { "x": 0.16272189, "y": 0.076045625 }] } } }]
        }] } });
        let o = VanBanOcr::tu_phan_hoi(&v, &[3]).unwrap();
        let k = o.hop[0].unwrap();
        // Góc trên trái của văn bản đứng → mép phải, phía trên của trang ngang
        assert!(k[0] > 0.92 && k[2] < 0.95 && k[1] > 0.15 && k[3] < 0.2, "{k:?}");
        assert_eq!(o.trang_tok, vec![3]);
    }

    #[test]
    fn vung_gop_theo_dong_va_gan_dung() {
        // 2 dòng: "Về việc thẩm định" / "nhiệm vụ quy hoạch"
        let text = "Về việc thẩm định\nnhiệm vụ quy hoạch";
        let mut o = ocr(text, &[]);
        o.hop = o.tok.iter().enumerate().map(|(i, _)| {
            let (dong, cot) = if i < 4 { (0.0, i as f32) } else { (1.0, (i - 4) as f32) };
            Some([0.1 + cot * 0.1, 0.2 + dong * 0.05, 0.18 + cot * 0.1, 0.24 + dong * 0.05])
        }).collect();
        let ty = truong("trich_yeu", ChuanHoa::GiuNguyen);
        let c = cham_dai(&o, &ty, "Về việc thẩm định nhiệm vụ quy hoạch");
        let v = o.vung(&c.doan, c.gan_dung).unwrap();
        assert_eq!(v.khung.len(), 2, "trích yếu 2 dòng → 2 khung");
        assert_eq!(v.khung[0], [1000, 2000, 4800, 2400]);
        assert!(!v.gan_dung);
        assert_eq!(gop_dong(&[[0.1, 0.1, 0.2, 0.12], [0.21, 0.1, 0.3, 0.125], [0.1, 0.2, 0.3, 0.22]]).len(), 2);
        // Không thấy số → khung của số OCR đọc được, gần đúng
        let t = "Số: 236/TTr";
        let mut o = ocr(t, &[]);
        o.hop = vec![Some([0.1, 0.1, 0.15, 0.12]), Some([0.16, 0.1, 0.3, 0.12])];
        let l = LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen), truong("ky_hieu", ChuanHoa::GiuNguyen)] };
        let d = cham(&l, &["286".into(), "".into()], &[], &[], &o);
        let (diem, vung) = d[0].clone().unwrap();
        assert_eq!(diem.ly_do, "OCR đọc: 236");
        let vung = vung.unwrap();
        assert!(vung.gan_dung);
        assert_eq!(vung.khung, vec![[1600, 1000, 3000, 1200]]);
        assert_eq!(d[1], None);
        // Không có khung chữ (dữ liệu giả không toạ độ) → không vùng
        assert_eq!(cham(&l, &["236".into(), "".into()], &[], &[], &ocr(t, &[]))[0].as_ref().unwrap().1, None);
    }

    #[test]
    fn gia_tri_goc_truoc_chuan_hoa_duoc_thu() {
        // Chuẩn hoá đổi UBND → Ủy ban nhân dân (trích yếu không thử viết tắt) nhưng văn bản in "UBND": giá trị gốc khớp
        let o = ocr("Kế hoạch của UBND tỉnh về phòng chống thiên tai", &[]);
        let ty = truong("trich_yeu", ChuanHoa::GiuNguyen);
        let chuan = "Kế hoạch của Ủy ban nhân dân tỉnh về phòng chống thiên tai";
        assert!(cham_tot(&o, &ty, chuan, "", None).unwrap().diem < 0.85);
        assert!(cham_tot(&o, &ty, chuan, "Kế hoạch của UBND tỉnh về phòng chống thiên tai", None).unwrap().diem > 0.97);
        // Loại: giá trị danh sách "02: Quyết định" — tô chữ tên loại ở đầu
        let t = "UBND TỈNH\nQUYẾT ĐỊNH\nVề việc giao đất theo quyết định số 5";
        let mut o = ocr(t, &[]);
        o.hop = o.tok.iter().map(|_| Some([0.1, 0.1, 0.2, 0.12])).collect();
        let c = cham_loai(&o, "02: Quyết định").unwrap();
        assert_eq!(c.doan, vec![(vi_tri(t, "QUYẾT"), vi_tri(t, "QUYẾT") + 10)]);
    }

    #[test]
    fn luu_doc_vung_va_tuong_thich_ban_ghi_cu() {
        let v = VungOcr { trang: 1, khung: vec![[1000, 2000, 4800, 2400]], gan_dung: true, uoc_luong: false };
        let s = serde_json::to_string(&v).unwrap();
        assert_eq!(s, r#"{"trang":1,"khung":[[1000,2000,4800,2400]],"gan_dung":true}"#);
        assert_eq!(serde_json::from_str::<VungOcr>(&s).unwrap(), v);
        assert_eq!(serde_json::from_str::<VungOcr>(r#"{"trang":1,"khung":[]}"#).unwrap().gan_dung, false);
        assert_eq!(v.khung_01(), vec![[0.1, 0.2, 0.48, 0.24]]);
        // Bản ghi cũ không có "vung": đọc được, không tô
        let b: super::super::luu::BanGhi = serde_json::from_str(r#"{"file":"a.pdf","loai":"x","gia_tri":{"so":"1"}}"#).unwrap();
        assert!(b.vung.is_empty());
        let mut b2 = b.clone();
        b2.vung.insert("so".into(), v.clone());
        let s = serde_json::to_string(&b2).unwrap();
        assert_eq!(serde_json::from_str::<super::super::luu::BanGhi>(&s).unwrap().vung["so"], v);
        assert!(!serde_json::to_string(&b).unwrap().contains("vung"), "không có vùng thì không ghi");
    }

    #[test]
    fn khoi_khop_nhu_difflib() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        // difflib.SequenceMatcher(None, "abxcd", "abcd", autojunk=False).get_matching_blocks() → (0,0,2), (3,2,2)
        assert_eq!(khoi_khop(&c("abxcd"), &c("abcd")), vec![(0, 0, 2), (3, 2, 2)]);
        // "qabxcd" / "abycdf" → (1,0,2), (4,3,2)
        assert_eq!(khoi_khop(&c("qabxcd"), &c("abycdf")), vec![(1, 0, 2), (4, 3, 2)]);
        assert_eq!(khoi_khop(&c("abc"), &c("xyz")), vec![]);
    }

    #[test]
    fn o_trong_trang_cuoi_danh_sach_khong_doi_chieu() {
        let o = ocr(VB, &[]);
        let mut nk = truong("nguoi_ky", ChuanHoa::GiuNguyen);
        nk.mo_ta = "Người ký ở trang cuối".into();
        let mut loai = truong("loai_tai_lieu", ChuanHoa::DanhSach);
        loai.danh_sach = vec!["15: Tờ trình".into(), "32: Khác".into()];
        let l = LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen), nk, loai.clone(), loai.clone(), loai, truong("muc_do", ChuanHoa::DanhSach)] };
        let d = cham(&l, &["".into(), "NGUYỄN VĂN A".into(), "15: Tờ trình".into(), "32: Khác".into(), "07: Thông báo".into(), "Thường".into()], &[], &[], &o);
        assert_eq!(d[0], None, "ô trống");
        assert_eq!(d[1], None, "trường trang cuối");
        assert!(d[2].as_ref().unwrap().0.diem >= 98, "thấy tên loại");
        assert_eq!(d[3], None, "loại Khác không in trên văn bản");
        assert_eq!(d[4].as_ref().unwrap().0.ly_do, "OCR không thấy tên loại văn bản");
        assert_eq!(d[5], None, "danh sách khác loại văn bản");
    }

    #[test]
    fn ap_dung_loi_ocr_khong_hong_ket_qua() {
        let l = LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen), truong("ngay", ChuanHoa::Ngay)] };
        let goc = KetQua { so_trang: 1, gia_tri: vec!["236".into(), "2020".into()], tho: vec![], thoi_gian: Default::default(), loi_trang: vec![], token: (0, 0), mo_hinh: String::new(), diem: vec![None, Some(DiemO { diem: 79, ly_do: "thiếu ngày".into() })], canh_bao_ocr: None, vung: vec![] };
        let mut kq = goc.clone();
        ap_dung(&mut kq, &l, Err("Document AI báo lỗi 500: Internal".into()));
        assert_eq!(kq.gia_tri, goc.gia_tri);
        assert_eq!(kq.diem[0], None);
        assert_eq!(kq.diem[1].as_ref().unwrap().diem, 79, "điểm chỉ từ nguồn khác");
        assert_eq!(kq.diem[1].as_ref().unwrap().ly_do, "thiếu ngày; Không đối chiếu được OCR: Document AI báo lỗi 500: Internal");
        assert_eq!(kq.canh_bao_ocr.as_deref(), Some("Không đối chiếu được OCR: Document AI báo lỗi 500: Internal"));
        let mut kq = goc.clone();
        ap_dung(&mut kq, &l, Ok(ocr(VB, &[])));
        assert!(kq.diem[0].as_ref().unwrap().diem >= 98);
        assert_eq!(kq.diem[1], Some(DiemO { diem: 30, ly_do: "thiếu ngày; Thiếu ngày/tháng, OCR đọc: 10/02/2020".into() }));
        assert_eq!(kq.canh_bao_ocr, None);
    }

    /// Gắn khung giả cho từng chữ: dòng văn bản thứ k (theo dấu xuống dòng) nằm ở độ cao `dong[k]`, chữ xếp từ trái sang.
    fn co_khung(mut o: VanBanOcr, dong: &[f32]) -> VanBanOcr {
        let mut cot = vec![0usize; dong.len()];
        o.hop = o.tok.iter().map(|(a, _, _)| {
            let k = o.chu[..*a].iter().filter(|c| **c == '\n').count();
            let x = 0.05 + cot[k] as f32 * 0.08;
            cot[k] += 1;
            Some([x, dong[k], x + 0.07, dong[k] + 0.02])
        }).collect();
        o.tinh_vung_dau();
        o
    }

    #[test]
    fn doc_box_2d_dung_va_sai_dang() {
        use serde_json::json as j;
        assert_eq!(doc_box_2d(&j!([100, 200, 150, 600])), Some([0.2, 0.1, 0.6, 0.15]), "[ymin, xmin, ymax, xmax] → [trái, trên, phải, dưới]");
        assert_eq!(doc_box_2d(&j!([[100, 200, 150, 600]])), Some([0.2, 0.1, 0.6, 0.15]), "lồng 1 lớp");
        assert_eq!(doc_box_2d(&j!(["100", "200", "150", "600"])), Some([0.2, 0.1, 0.6, 0.15]), "số dạng chuỗi");
        for sai in [j!([]), j!([1, 2, 3]), j!([100, 200, 50, 600]), j!([100, 200, 150, 1200]), j!([-1, 0, 10, 10]), j!("100,200,150,600"), j!(null), j!({ "y": 1 }), j!([1, "a", 3, 4]), j!([100, 200, 100, 600])] {
            assert_eq!(doc_box_2d(&sai), None, "{sai}");
        }
        // Nới 15% mỗi chiều quanh tâm, không ra ngoài trang
        let k = noi_khung([0.2, 0.1, 0.6, 0.2], 0.15);
        assert!((k[0] - 0.17).abs() < 1e-5 && (k[1] - 0.0925).abs() < 1e-5 && (k[2] - 0.63).abs() < 1e-5 && (k[3] - 0.2075).abs() < 1e-5, "{k:?}");
        assert_eq!(noi_khung([0.0, 0.0, 1.0, 1.0], 0.15), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn vung_mo_hinh_tu_cau_tra_loi_khong_hong_gia_tri() {
        let l = LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen), truong("ngay", ChuanHoa::Ngay), truong("loai", ChuanHoa::DanhSach), truong("tac_gia", ChuanHoa::GiuNguyen)] };
        let tl = r#"{"so": "15", "ngay": "", "loai": "32: Khác", "tac_gia": "UBND", "so_box_2d": [100, 200, 120, 300], "ngay_box_2d": [1, 2, 3, 4], "loai_box_2d": [10, 10, 20, 900], "tac_gia_box_2d": "sai"}"#;
        let m = super::super::doc_json::doc_khop(tl, &["so", "ngay", "loai", "tac_gia"]).unwrap();
        let gia_tri: Vec<String> = ["so", "ngay", "loai", "tac_gia"].iter().map(|b| super::super::doc_json::chuoi(&m, b)).collect();
        assert_eq!(gia_tri, ["15", "", "32: Khác", "UBND"], "khoá khung không lẫn vào giá trị");
        let v = vung_mo_hinh(&l, &m, &gia_tri, &[1]);
        let so = v[0].clone().unwrap();
        assert!(so.uoc_luong && !so.gan_dung && so.trang == 1);
        assert_eq!(so.khung, vec![[1925, 985, 3075, 1215]], "đã nới 15%");
        assert_eq!(v[1], None, "ô trống không tô");
        assert_eq!(v[2], None, "loại không in tên trên văn bản");
        assert_eq!(v[3], None, "khung sai dạng bỏ qua");
        let s = serde_json::to_string(&so).unwrap();
        assert!(s.contains(r#""uoc_luong":true"#) && !s.contains("gan_dung"));
        // Số trang của khung: trang thứ k của tài liệu đã gửi → trang gốc; sai dạng / ngoài số trang đã gửi → bỏ khung
        let tl2 = r#"{"so": "15", "tac_gia": "UBND", "so_box_2d": [100, 200, 120, 300], "so_box_2d_trang": 2, "tac_gia_box_2d": [1, 1, 9, 9], "tac_gia_box_2d_trang": 7}"#;
        let m2 = super::super::doc_json::doc_khop(tl2, &["so", "tac_gia"]).unwrap();
        let g2 = vec!["15".to_string(), "".into(), "".into(), "UBND".into()];
        let v2 = vung_mo_hinh(&l, &m2, &g2, &[3, 5, 9]);
        assert_eq!(v2[0].as_ref().unwrap().trang, 5, "trang 2 của PDF gửi (gồm trang 3, 5, 9) = trang 5 gốc");
        assert_eq!(v2[3], None, "trang 7 ngoài 3 trang đã gửi");
        assert_eq!(vung_mo_hinh(&l, &m2, &g2, &[])[3].as_ref().unwrap().trang, 7, "gửi cả file: giữ nguyên số trang");
        assert_eq!((trang_khung(Some(&serde_json::json!("2")), 3), trang_khung(Some(&serde_json::json!(0)), 3), trang_khung(Some(&serde_json::json!("x")), 3)), (Some(2), None, None));
    }

    #[test]
    fn chon_cho_khop_gan_khung_mo_hinh_hoac_nua_tren() {
        // "236" xuất hiện 2 lần: dòng 0 ở cuối trang, dòng 1 ở đầu trang (thứ tự văn bản ≠ vị trí)
        let o = co_khung(ocr("Phụ lục 236\nSố: 236/TTr", &[]), &[0.9, 0.1]);
        let (a1, a2) = (vi_tri("Phụ lục 236\nSố: 236/TTr", "236"), vi_tri("Phụ lục 236\nSố: 236/TTr", "236/"));
        assert_eq!(cham_so(&o, "236", None).doan, vec![(a2, a2 + 3)], "không có khung mô hình: chỗ ở nửa trên trang");
        let goi_y = VungOcr { trang: 1, khung: vec![[400, 8800, 3000, 9300]], gan_dung: false, uoc_luong: true };
        assert_eq!(cham_so(&o, "236", Some(&goi_y)).doan, vec![(a1, a1 + 3)], "gần khung mô hình nhất");
        let khac_trang = VungOcr { trang: 2, ..goi_y.clone() };
        assert_eq!(cham_so(&o, "236", Some(&khac_trang)).doan, vec![(a2, a2 + 3)], "khung trang khác: không dùng");
        // Không có khung chữ: chỗ đầu tiên theo văn bản
        assert_eq!(cham_so(&ocr("Phụ lục 236\nSố: 236/TTr", &[]), "236", None).doan, vec![(a1, a1 + 3)]);
    }

    #[test]
    fn loai_ngay_so_trong_dau_cong_van_den() {
        // Dấu "CÔNG VĂN ĐẾN" góc trên trái (dòng 0, 2); ngày 12/02/2020 trong dấu ở dòng 2 (xa chữ "đến" theo thứ tự văn
        // bản: luật cửa sổ chữ không bắt được) và ngày văn bản thật ở dòng 3
        let t = "CÔNG VĂN ĐẾN\nCăn cứ Luật Tổ chức chính quyền địa phương đã được sửa đổi bổ sung và các văn bản\nNgày: 12/02/2020\nHà Nội, 12/02/2020";
        let o = co_khung(ocr(t, &[]), &[0.10, 0.6, 0.14, 0.3]);
        assert_eq!(o.vung_dau.len(), 1);
        let c = cham_ngay(&o, "12/02/2020", None);
        let a = vi_tri(t, "Hà Nội, 12") + 8;
        assert_eq!(c.doan, vec![(a, a + 10)], "bỏ ngày trong dấu, lấy ngày văn bản");
        // Chỉ có ngày trong dấu
        let t2 = "CÔNG VĂN ĐẾN\nCăn cứ Luật Tổ chức chính quyền địa phương đã được sửa đổi bổ sung và các văn bản\nNgày: 12/02/2020";
        let o2 = co_khung(ocr(t2, &[]), &[0.10, 0.6, 0.14]);
        assert_eq!(cham_ngay(&o2, "12/02/2020", None).dl(), (DIEM_KHONG_THAY, "OCR chỉ thấy giá trị này trong dấu công văn đến / chữ ký số".into()));
        // Dòng kề nhưng ngoài vùng dấu (xa phía dưới) vẫn dùng được
        let o3 = co_khung(ocr(t2, &[]), &[0.10, 0.6, 0.40]);
        assert!(cham_ngay(&o3, "12/02/2020", None).diem > 0.98);
    }

    #[test]
    fn ap_dung_uu_tien_khung_ocr_roi_toi_khung_mo_hinh() {
        let l = LoaiTaiLieu { ten: "x".into(), huong_dan: String::new(), truong: vec![truong("so", ChuanHoa::GiuNguyen), truong("trich_yeu", ChuanHoa::GiuNguyen), truong("ghi_chu", ChuanHoa::GiuNguyen)] };
        let mh = |y: u16| Some(VungOcr { trang: 1, khung: vec![[500, y, 3000, y + 300]], gan_dung: false, uoc_luong: true });
        let mut kq = KetQua { so_trang: 1, gia_tri: vec!["236".into(), "Kế hoạch phòng chống lụt bão".into(), "".into()], tho: vec![], thoi_gian: Default::default(), loi_trang: vec![], token: (0, 0), mo_hinh: String::new(), diem: vec![None, None, None], canh_bao_ocr: None, vung: vec![mh(1000), mh(5000), None] };
        let o = co_khung(ocr("Số: 236/TTr\nVề việc khác hẳn", &[]), &[0.1, 0.2]);
        ap_dung(&mut kq, &l, Ok(o));
        let so = kq.vung[0].clone().unwrap();
        assert!(!so.uoc_luong, "OCR khớp: dùng khung OCR");
        let ty = kq.vung[1].clone().unwrap();
        assert!(ty.uoc_luong && ty.khung == vec![[500, 5000, 3000, 5300]], "OCR không khớp đoạn nào: giữ khung mô hình");
        assert_eq!(kq.vung[2], None);
        // OCR lỗi: giữ khung mô hình
        let mut kq2 = KetQua { vung: vec![mh(1000), None, None], ..kq.clone() };
        ap_dung(&mut kq2, &l, Err("x".into()));
        assert!(kq2.vung[0].as_ref().unwrap().uoc_luong);
    }

    /// So bản Rust với kết quả đối chiếu của script thử nghiệm: `DEMA4_OCR_KQ` = thư mục `kq/*.json` (văn bản OCR đã lưu),
    /// `DEMA4_OCR_DC` = file `dc_*.json` (điểm OCR từng ô của script). In các ô lệch (ô trống bỏ qua: bản app không chấm).
    #[test]
    #[ignore]
    fn so_voi_script_thu_nghiem() {
        let (Ok(kq), Ok(dc)) = (std::env::var("DEMA4_OCR_KQ"), std::env::var("DEMA4_OCR_DC")) else { return };
        let mut ocr_theo_url = std::collections::HashMap::new();
        for f in std::fs::read_dir(&kq).unwrap().flatten() {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(f.path()).unwrap()).unwrap();
            let doan = |k: &str| v[k].as_array().unwrap().iter().map(|x| (x[0].as_u64().unwrap() as usize, x[1].as_u64().unwrap() as usize, x[2].as_f64().unwrap())).collect::<Vec<_>>();
            let url = v["url"].as_str().unwrap();
            ocr_theo_url.insert(url.rsplit("A4/A4/").next().unwrap().to_string(), VanBanOcr::moi(v["text"].as_str().unwrap_or_default(), doan("tok"), doan("sym")));
        }
        let d: Value = serde_json::from_str(&std::fs::read_to_string(dc).unwrap()).unwrap();
        let (mut cung, mut lech) = (0, 0);
        for x in d["o"].as_array().unwrap() {
            let (url, bien, v) = (x["url"].as_str().unwrap(), x["bien"].as_str().unwrap(), x["gia_tri"].as_str().unwrap());
            let Some(o) = ocr_theo_url.get(url) else { continue };
            let mut t = match bien {
                "ngay" => truong(bien, ChuanHoa::Ngay),
                "loai_tai_lieu" => truong(bien, ChuanHoa::DanhSach),
                _ => truong(bien, ChuanHoa::GiuNguyen),
            };
            if bien == "tac_gia" {
                t.danh_sach = vec!["UBND => Ủy ban nhân dân".into(), "KKT => Khu kinh tế".into(), "BQL => Ban Quản lý".into()];
            }
            let rust = cham_o(o, &t, v, None).map(|c| ((c.diem * 100.0).round() as i64, c.ly_do));
            let py = x["ocr"].as_f64().map(|s| (s * 100.0).round() as i64);
            if v.trim().is_empty() {
                continue;
            }
            if rust.as_ref().map(|r| r.0) == py {
                cung += 1;
            } else {
                lech += 1;
                println!("LỆCH {url} {bien} '{v}': rust {rust:?} · script {py:?} {}", x["ocr_ly_do"]);
            }
        }
        println!("cùng điểm {cung} ô, lệch {lech} ô");
    }
}
