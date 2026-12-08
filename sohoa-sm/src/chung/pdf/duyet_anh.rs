//! Duyệt nội dung 1 trang PDF để biết ảnh nào được vẽ ở đâu: bộ đọc toán tử tối thiểu (`q Q cm Do BI`) theo dõi ma trận
//! hiện hành (CTM), đi vào Form XObject (nhân `/Matrix`, giới hạn độ sâu), ghi ảnh XObject kèm đường tên tài nguyên và
//! CTM; ảnh inline chỉ ghi CTM (không sửa được).
//!
//! Ma trận dạng `[a b c d e f]`, điểm hàng `(x, y, 1)`: `x' = a x + c y + e`, `y' = b x + d y + f`.

use mupdf::pdf::{PdfDocument, PdfObject};

pub type Ma6 = [f64; 6];

pub const DONG_NHAT: Ma6 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Phép `a` rồi `b` (`p · a · b`).
pub fn nhan(a: Ma6, b: Ma6) -> Ma6 {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

pub fn ap(m: Ma6, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// Ma trận ngược; suy biến (hoặc không hữu hạn) → `None`.
pub fn nghich(m: Ma6) -> Option<Ma6> {
    let det = m[0] * m[3] - m[1] * m[2];
    if !det.is_finite() || det.abs() < 1e-18 {
        return None;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    let r = [a, b, c, d, -(m[4] * a + m[5] * c), -(m[4] * b + m[5] * d)];
    r.iter().all(|v| v.is_finite()).then_some(r)
}

/// Độ sâu Form lồng nhau tối đa.
const SAU_TOI_DA: usize = 8;
/// Số lệnh vẽ (`Do` / `BI`) tối đa của 1 trang — chặn trang cố ý khuếch đại (Form gọi lại Form).
const VE_TOI_DA: usize = 20_000;
/// Độ dài nội dung 1 luồng tối đa (byte).
const ND_TOI_DA: usize = 256 << 20;
/// Toán hạng giữ lại tối đa.
const TOAN_HANG_TOI_DA: usize = 64;

/// 1 lần vẽ ảnh XObject.
pub struct LanVe {
    /// Tên trong `XObject` của từng tầng tài nguyên: trang → (Form →)* ảnh.
    pub duong: Vec<Vec<u8>>,
    pub anh: PdfObject,
    /// Số hiệu đối tượng gián tiếp của ảnh (nhận diện cùng 1 ảnh vẽ nhiều lần).
    pub so_doi_tuong: i32,
    pub ctm: Ma6,
}

#[derive(Default)]
pub struct KetQuaQuet {
    pub anh: Vec<LanVe>,
    /// CTM của các ảnh inline (`BI … EI`).
    pub inline: Vec<Ma6>,
    /// Nội dung quá lớn / quá nhiều lệnh vẽ → kết quả chỉ là một phần.
    pub bi_cat: bool,
}

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

enum Tok {
    So(f64),
    Ten(Vec<u8>),
    Lenh(Vec<u8>),
    Khac,
}

struct Doc<'a> {
    b: &'a [u8],
    i: usize,
}

fn la_trang(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn la_phan_cach(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

impl<'a> Doc<'a> {
    fn bo_trang(&mut self) {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if la_trang(c) {
                self.i += 1;
            } else if c == b'%' {
                while self.i < self.b.len() && !matches!(self.b[self.i], 10 | 13) {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    fn tu_thuong(&mut self) -> &'a [u8] {
        let dau = self.i;
        while self.i < self.b.len() && !la_trang(self.b[self.i]) && !la_phan_cach(self.b[self.i]) {
            self.i += 1;
        }
        &self.b[dau..self.i]
    }

    fn tiep(&mut self) -> Option<Tok> {
        self.bo_trang();
        let c = *self.b.get(self.i)?;
        match c {
            b'/' => {
                self.i += 1;
                let t = self.tu_thuong();
                let mut ten = Vec::with_capacity(t.len());
                let mut k = 0;
                while k < t.len() {
                    if t[k] == b'#' && k + 2 < t.len() {
                        if let (Some(h), Some(l)) = (hex(t[k + 1]), hex(t[k + 2])) {
                            ten.push(h << 4 | l);
                            k += 3;
                            continue;
                        }
                    }
                    ten.push(t[k]);
                    k += 1;
                }
                Some(Tok::Ten(ten))
            }
            b'(' => {
                self.i += 1;
                let mut sau = 1usize;
                while self.i < self.b.len() && sau > 0 {
                    match self.b[self.i] {
                        b'\\' => self.i += 1,
                        b'(' => sau += 1,
                        b')' => sau -= 1,
                        _ => {}
                    }
                    self.i += 1;
                }
                Some(Tok::Khac)
            }
            b'<' => {
                if self.b.get(self.i + 1) == Some(&b'<') {
                    self.i += 2;
                } else {
                    while self.i < self.b.len() && self.b[self.i] != b'>' {
                        self.i += 1;
                    }
                    self.i += 1;
                }
                Some(Tok::Khac)
            }
            b'>' | b'[' | b']' | b'{' | b'}' | b')' => {
                self.i += if c == b'>' && self.b.get(self.i + 1) == Some(&b'>') { 2 } else { 1 };
                Some(Tok::Khac)
            }
            _ => {
                let t = self.tu_thuong();
                if t.is_empty() {
                    self.i += 1;
                    return Some(Tok::Khac);
                }
                if matches!(t[0], b'0'..=b'9' | b'+' | b'-' | b'.') {
                    if let Some(v) = std::str::from_utf8(t).ok().and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                        return Some(Tok::So(v));
                    }
                }
                Some(Tok::Lenh(t.to_vec()))
            }
        }
    }

    /// Sau `ID`: bỏ qua dữ liệu ảnh inline tới `EI` (đứng sau khoảng trắng, theo sau khoảng trắng / hết luồng).
    fn bo_du_lieu_inline(&mut self) {
        // đúng 1 ký tự trắng sau ID
        if self.i < self.b.len() && la_trang(self.b[self.i]) {
            self.i += 1;
        }
        let mut k = self.i;
        while k + 1 < self.b.len() {
            if self.b[k] == b'E' && self.b[k + 1] == b'I' && (k == 0 || la_trang(self.b[k - 1])) && (k + 2 >= self.b.len() || la_trang(self.b[k + 2])) {
                self.i = k + 2;
                return;
            }
            k += 1;
        }
        self.i = self.b.len();
    }
}

fn doc_ma_tran(o: &PdfObject) -> Option<Ma6> {
    if !o.is_array().ok()? || o.len().ok()? != 6 {
        return None;
    }
    let mut m = [0f64; 6];
    for (i, v) in m.iter_mut().enumerate() {
        *v = f64::from(o.get_array(i as i32).ok()??.as_float().ok()?);
    }
    m.iter().all(|v| v.is_finite()).then_some(m)
}

struct Ctx {
    kq: KetQuaQuet,
    so_ve: usize,
}

fn quet_nd(doc: &PdfDocument, ctx: &mut Ctx, nd: &[u8], res: Option<&PdfObject>, ctm0: Ma6, duong: &mut Vec<Vec<u8>>) -> Result<(), String> {
    let mut d = Doc { b: nd, i: 0 };
    let mut ctm = ctm0;
    let mut ngan_xep: Vec<Ma6> = Vec::new();
    let mut toan_hang: Vec<Tok> = Vec::new();
    while let Some(t) = d.tiep() {
        let lenh = match t {
            Tok::Lenh(l) => l,
            t => {
                if toan_hang.len() >= TOAN_HANG_TOI_DA {
                    toan_hang.remove(0);
                }
                toan_hang.push(t);
                continue;
            }
        };
        match lenh.as_slice() {
            b"q" => ngan_xep.push(ctm),
            b"Q" => {
                if let Some(m) = ngan_xep.pop() {
                    ctm = m;
                }
            }
            b"cm" => {
                let so: Vec<f64> = toan_hang.iter().rev().take(6).filter_map(|t| if let Tok::So(v) = t { Some(*v) } else { None }).collect();
                if so.len() == 6 {
                    ctm = nhan([so[5], so[4], so[3], so[2], so[1], so[0]], ctm);
                }
            }
            b"Do" => {
                if let Some(Tok::Ten(ten)) = toan_hang.last() {
                    ctx.so_ve += 1;
                    if ctx.so_ve > VE_TOI_DA {
                        ctx.kq.bi_cat = true;
                        return Ok(());
                    }
                    ve_xobject(doc, ctx, res, ten, ctm, duong)?;
                }
            }
            b"BI" => {
                ctx.so_ve += 1;
                if ctx.so_ve > VE_TOI_DA {
                    ctx.kq.bi_cat = true;
                    return Ok(());
                }
                ctx.kq.inline.push(ctm);
                // bỏ cặp khoá-giá trị tới ID rồi dữ liệu tới EI
                while let Some(t) = d.tiep() {
                    if matches!(&t, Tok::Lenh(l) if l == b"ID") {
                        d.bo_du_lieu_inline();
                        break;
                    }
                }
            }
            _ => {}
        }
        toan_hang.clear();
    }
    Ok(())
}

fn ve_xobject(doc: &PdfDocument, ctx: &mut Ctx, res: Option<&PdfObject>, ten: &[u8], ctm: Ma6, duong: &mut Vec<Vec<u8>>) -> Result<(), String> {
    let Some(res) = res else { return Ok(()) };
    let Ok(ten_str) = std::str::from_utf8(ten) else { return Ok(()) };
    let Some(xo) = res.get_dict("XObject").map_err(loi)? else { return Ok(()) };
    let Some(muc) = xo.get_dict(ten_str).map_err(loi)? else { return Ok(()) };
    let Some(loai) = muc.get_dict("Subtype").map_err(loi)? else { return Ok(()) };
    let loai = loai.as_name().unwrap_or_default();
    duong.push(ten.to_vec());
    let kq = match loai.as_slice() {
        b"Image" => {
            if let Ok(so) = muc.as_indirect() {
                ctx.kq.anh.push(LanVe { duong: duong.clone(), anh: muc, so_doi_tuong: so, ctm });
            }
            Ok(())
        }
        b"Form" if duong.len() <= SAU_TOI_DA => {
            let ma_tran = muc.get_dict("Matrix").map_err(loi)?.and_then(|m| doc_ma_tran(&m)).unwrap_or(DONG_NHAT);
            let nd = muc.read_stream().map_err(loi)?;
            if nd.len() > ND_TOI_DA {
                ctx.kq.bi_cat = true;
                Ok(())
            } else {
                let res_form = muc.get_dict("Resources").map_err(loi)?;
                quet_nd(doc, ctx, &nd, res_form.as_ref().or(Some(res)), nhan(ma_tran, ctm), duong)
            }
        }
        b"Form" => {
            ctx.kq.bi_cat = true;
            Ok(())
        }
        _ => Ok(()),
    };
    duong.pop();
    kq
}

/// Các lần vẽ ảnh của `trang` (đối tượng trang của `doc`), theo thứ tự vẽ.
pub fn quet_trang(doc: &PdfDocument, trang: &PdfObject) -> Result<KetQuaQuet, String> {
    let mut ctx = Ctx { kq: KetQuaQuet::default(), so_ve: 0 };
    let Some(nd) = trang.get_dict("Contents").map_err(loi)? else { return Ok(ctx.kq) };
    let mut buf: Vec<u8> = Vec::new();
    if nd.is_array().map_err(loi)? {
        for it in nd.array_iter().map_err(loi)? {
            let it = it.map_err(loi)?;
            if let Ok(b) = it.read_stream() {
                buf.extend_from_slice(&b);
                buf.push(b'\n');
            }
            if buf.len() > ND_TOI_DA {
                ctx.kq.bi_cat = true;
                break;
            }
        }
    } else if nd.is_stream().map_err(loi)? {
        buf = nd.read_stream().map_err(loi)?;
    }
    let res = trang.get_dict_inheritable("Resources").map_err(loi)?;
    quet_nd(doc, &mut ctx, &buf, res.as_ref(), DONG_NHAT, &mut Vec::new())?;
    Ok(ctx.kq)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lenh(nd: &str) -> Vec<String> {
        let mut d = Doc { b: nd.as_bytes(), i: 0 };
        let mut ra = Vec::new();
        while let Some(t) = d.tiep() {
            ra.push(match t {
                Tok::So(v) => format!("#{v}"),
                Tok::Ten(n) => format!("/{}", String::from_utf8_lossy(&n)),
                Tok::Lenh(l) => String::from_utf8_lossy(&l).into_owned(),
                Tok::Khac => "~".into(),
            });
        }
        ra
    }

    #[test]
    fn tach_tu_so_ten_chuoi_va_bo_chu_thich() {
        assert_eq!(lenh("q 1 0 0 -1 .5 +2 cm /Im#30 Do Q"), ["q", "#1", "#0", "#0", "#-1", "#0.5", "#2", "cm", "/Im0", "Do", "Q"]);
        assert_eq!(lenh("(a (b) \\) c) Tj % ghi chú Do\n/X Do"), ["~", "Tj", "/X", "Do"]);
        assert_eq!(lenh("<</A 1>> BDC <4142> Tj [1 (x)] TJ"), ["~", "/A", "#1", "~", "BDC", "~", "Tj", "~", "#1", "~", "~", "TJ"]);
    }

    #[test]
    fn nhan_va_nghich_ma_tran() {
        let m = [2.0, 0.0, 0.0, -3.0, 10.0, 20.0];
        let n = nghich(m).unwrap();
        let (x, y) = ap(m, 4.0, 5.0);
        let (u, v) = ap(n, x, y);
        assert!((u - 4.0).abs() < 1e-12 && (v - 5.0).abs() < 1e-12);
        // a rồi b
        assert_eq!(ap(nhan([1.0, 0.0, 0.0, 1.0, 5.0, 0.0], [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]), 1.0, 1.0), (12.0, 2.0));
        assert!(nghich([1.0, 2.0, 2.0, 4.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn bo_qua_anh_inline_an_chua_chuoi_giong_lenh() {
        let mut d = Doc { b: b"BI /W 2 /H 2 ID \x00EI\x01 EI Q", i: 0 };
        // BI
        assert!(matches!(d.tiep(), Some(Tok::Lenh(l)) if l == b"BI"));
        while let Some(t) = d.tiep() {
            if matches!(&t, Tok::Lenh(l) if l == b"ID") {
                d.bo_du_lieu_inline();
                break;
            }
        }
        assert!(matches!(d.tiep(), Some(Tok::Lenh(l)) if l == b"Q"));
    }
}
