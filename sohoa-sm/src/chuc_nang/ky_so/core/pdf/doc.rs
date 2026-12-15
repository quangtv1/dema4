//! Đọc PDF để ký nối bản: object qua `lopdf` (kể cả object stream, file
//! hybrid-reference), phần đuôi file (`startxref`, kiểu xref cuối) tự đọc, cây trang có kế thừa
//! `MediaBox` / `CropBox` / `Rotate`.

use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat, xref::XrefType};

use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};

/// Hình chữ nhật theo điểm (pt), gốc ở góc dưới trái.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn top(&self) -> f64 {
        self.y + self.height
    }

    fn from_array(values: &[f64]) -> Option<Self> {
        let [a, b, c, d] = values else { return None };
        let (x0, x1) = if a <= c { (*a, *c) } else { (*c, *a) };
        let (y0, y1) = if b <= d { (*b, *d) } else { (*d, *b) };
        (x1 > x0 && y1 > y0).then(|| Self::new(x0, y0, x1 - x0, y1 - y0))
    }

    fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.top().min(other.top());
        (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// Một trang.
#[derive(Debug, Clone)]
pub struct PageInfo {
    /// Số trang, từ 1.
    pub number: u32,
    pub id: ObjectId,
    pub media_box: Rect,
    /// `CropBox ∩ MediaBox` (mặc định bằng MediaBox).
    pub crop_box: Rect,
    /// 0, 90, 180, 270.
    pub rotation: i32,
}

impl PageInfo {
    /// Khung người xem thấy: CropBox, đổi chiều rộng/cao khi trang xoay 90/270 (gốc vẫn ở góc dưới trái).
    pub fn display_box(&self) -> Rect {
        let c = self.crop_box;
        if self.rotation == 90 || self.rotation == 270 {
            Rect::new(0.0, 0.0, c.height, c.width)
        } else {
            Rect::new(0.0, 0.0, c.width, c.height)
        }
    }
}

fn unsupported(message: impl Into<String>) -> LoiKy {
    LoiKy::new(ErrorCode::SignPdfStructureUnsupported, message)
}

/// File PDF đã mở.
#[derive(Debug)]
pub struct PdfFile {
    pub doc: Document,
    /// Offset của bảng / stream xref cuối (giá trị `startxref` cuối file).
    pub last_xref: usize,
    /// Xref cuối là stream (`/W [1 4 2]` khi ghi nối) hay bảng.
    pub xref_stream: bool,
    pub len: usize,
}

impl PdfFile {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        let last_xref = last_startxref(bytes)?;
        let doc = Document::load_mem(bytes).map_err(|e| {
            if e.to_string().to_lowercase().contains("encrypt") {
                LoiKy::new(
                    ErrorCode::SignPdfEncrypted,
                    "File PDF được mã hoá nên không ký số được.",
                )
            } else {
                unsupported(format!("Không đọc được cấu trúc file PDF: {e}"))
            }
        })?;
        let xref_stream = matches!(
            doc.reference_table.cross_reference_type,
            XrefType::CrossReferenceStream
        );
        Ok(Self {
            doc,
            last_xref,
            xref_stream,
            len: bytes.len(),
        })
    }

    pub fn root_id(&self) -> Result<ObjectId> {
        self.doc
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .map_err(|_| unsupported("File PDF không có Catalog (/Root)."))
    }

    pub fn catalog(&self) -> Result<&Dictionary> {
        self.doc
            .get_dictionary(self.root_id()?)
            .map_err(|_| unsupported("Không đọc được Catalog của file PDF."))
    }

    /// Số object kế tiếp còn trống.
    pub fn next_object_number(&self) -> u32 {
        let size = self
            .doc
            .trailer
            .get(b"Size")
            .and_then(Object::as_i64)
            .unwrap_or(0);
        u32::try_from(size).unwrap_or(0).max(self.doc.max_id + 1)
    }

    /// Lấy object, đi qua tham chiếu gián tiếp.
    pub fn resolve<'a>(&'a self, object: &'a Object) -> &'a Object {
        self.doc
            .dereference(object)
            .map(|(_, o)| o)
            .unwrap_or(object)
    }

    fn number(&self, object: &Object) -> Option<f64> {
        match self.resolve(object) {
            Object::Integer(i) => Some(*i as f64),
            Object::Real(r) => Some(f64::from(*r)),
            _ => None,
        }
    }

    fn rect_of(&self, object: &Object) -> Option<Rect> {
        let Object::Array(items) = self.resolve(object) else {
            return None;
        };
        let values: Vec<f64> = items.iter().filter_map(|o| self.number(o)).collect();
        Rect::from_array(&values)
    }

    /// Thuộc tính có kế thừa qua `/Parent` (MediaBox, CropBox, Rotate).
    fn inherited<'a>(&'a self, mut dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
        for _ in 0..64 {
            if let Ok(value) = dict.get(key) {
                return Some(value);
            }
            let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
            dict = self.doc.get_dictionary(parent).ok()?;
        }
        None
    }

    pub fn pages(&self) -> Result<Vec<PageInfo>> {
        let pages = self.doc.get_pages();
        if pages.is_empty() {
            return Err(unsupported("File PDF không có trang nào."));
        }
        let mut out = Vec::with_capacity(pages.len());
        for (number, id) in pages {
            let dict = self
                .doc
                .get_dictionary(id)
                .map_err(|_| unsupported(format!("Không đọc được trang {number} của file PDF.")))?;
            // Không có MediaBox thì mặc định A4 (giống trình xem thông dụng).
            let media_box = self
                .inherited(dict, b"MediaBox")
                .and_then(|o| self.rect_of(o))
                .unwrap_or(Rect::new(0.0, 0.0, 595.0, 842.0));
            let crop_box = self
                .inherited(dict, b"CropBox")
                .and_then(|o| self.rect_of(o))
                .and_then(|c| c.intersect(&media_box))
                .unwrap_or(media_box);
            let rotate = self
                .inherited(dict, b"Rotate")
                .and_then(|o| self.number(o))
                .unwrap_or(0.0);
            let rotation = ((rotate / 90.0).round() as i32 * 90).rem_euclid(360);
            out.push(PageInfo {
                number,
                id,
                media_box,
                crop_box,
                rotation,
            });
        }
        Ok(out)
    }

    /// Quyền `/P` của chữ ký chứng nhận `/DocMDP` (1, 2 hoặc 3; không ghi thì 2), `None` nếu file không có chữ ký
    /// chứng nhận.
    pub fn docmdp_p(&self) -> Option<u8> {
        let catalog = self.catalog().ok()?;
        let Object::Dictionary(perms) = self.resolve(catalog.get(b"Perms").ok()?) else {
            return None;
        };
        let Object::Dictionary(sig) = self.resolve(perms.get(b"DocMDP").ok()?) else {
            return None;
        };
        let Object::Array(refs) = self.resolve(sig.get(b"Reference").ok()?) else {
            return None;
        };
        refs.iter().find_map(|r| {
            let Object::Dictionary(entry) = self.resolve(r) else {
                return None;
            };
            let is_docmdp = entry
                .get(b"TransformMethod")
                .and_then(Object::as_name)
                .is_ok_and(|n| n == b"DocMDP");
            if !is_docmdp {
                return None;
            }
            let p = entry
                .get(b"TransformParams")
                .ok()
                .map(|o| self.resolve(o))
                .and_then(|o| o.as_dict().ok())
                .and_then(|d| d.get(b"P").ok())
                .and_then(|o| self.number(o))
                .unwrap_or(2.0);
            Some(if p <= 1.0 { 1 } else if p >= 3.0 { 3 } else { 2 })
        })
    }

    /// Kiểm điều kiện ký nối bản: không mã hoá, không có chữ ký chứng nhận `/DocMDP` P=1 hoặc P=2.
    ///
    /// P=2 chỉ cho điền biểu mẫu và ký vào ô chữ ký có sẵn; chữ ký của app tạo ô chữ ký mới và có thể thêm chú thích
    /// ảnh dấu, nên trình đọc PDF sẽ báo chữ ký chứng nhận cũ bị vi phạm. Chặn ngay để không làm hỏng văn bản.
    pub fn check_signable(&self) -> Result<()> {
        if self.doc.trailer.has(b"Encrypt") {
            return Err(LoiKy::new(
                ErrorCode::SignPdfEncrypted,
                "File PDF được mã hoá nên không ký số được.",
            ));
        }
        match self.docmdp_p() {
            Some(1) => {
                return Err(LoiKy::new(
                    ErrorCode::SignPdfLocked,
                    "File PDF đã có chữ ký chứng nhận không cho phép thay đổi (/DocMDP P=1) nên không ký thêm được.",
                ))
            }
            Some(2) => {
                return Err(LoiKy::new(
                    ErrorCode::SignPdfLocked,
                    "File PDF đã có chữ ký chứng nhận chỉ cho điền biểu mẫu (/DocMDP P=2): ký thêm sẽ làm chữ ký chứng nhận bị báo vi phạm nên không ký.",
                ))
            }
            _ => {}
        }
        Ok(())
    }
}

/// Giá trị `startxref` cuối file.
pub fn last_startxref(bytes: &[u8]) -> Result<usize> {
    let tail = &bytes[bytes.len().saturating_sub(2048)..];
    let at = tail
        .windows(9)
        .rposition(|w| w == b"startxref")
        .ok_or_else(|| unsupported("Không tìm thấy startxref ở cuối file PDF."))?;
    let digits: String = tail[at + 9..]
        .iter()
        .skip_while(|b| b.is_ascii_whitespace())
        .take_while(|b| b.is_ascii_digit())
        .map(|b| char::from(*b))
        .collect();
    digits
        .parse()
        .map_err(|_| unsupported("Giá trị startxref ở cuối file PDF không hợp lệ."))
}

// ----------------------------------------------------------------------------------------------
// Ghi object dạng văn bản cho phần nối thêm
// ----------------------------------------------------------------------------------------------

/// Số thực gọn: tối đa 4 chữ số thập phân, bỏ số 0 thừa, không dùng dạng mũ.
pub fn real(value: f64) -> String {
    if !value.is_finite() {
        return "0".into();
    }
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".into()
    } else {
        text.to_owned()
    }
}

/// Chuỗi văn bản PDF: ASCII in được ghi nguyên, còn lại UTF-16BE có BOM (như bản cũ).
pub fn text(value: &str) -> Object {
    if value.bytes().all(|b| (0x20..0x7F).contains(&b)) {
        Object::String(value.as_bytes().to_vec(), StringFormat::Literal)
    } else {
        let mut bytes = vec![0xFE, 0xFF];
        for unit in value.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        Object::String(bytes, StringFormat::Hexadecimal)
    }
}

pub fn hex_upper(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0xF)]));
    }
    out
}

pub(super) fn name(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'/');
    for byte in bytes {
        if (0x21..0x7F).contains(byte) && !b"()<>[]{}/%#".contains(byte) {
            out.push(*byte);
        } else {
            out.extend_from_slice(format!("#{byte:02X}").as_bytes());
        }
    }
}

/// Ghi `object` theo cú pháp PDF. Stream ghi cả từ điển lẫn dữ liệu (độ dài lấy từ dữ liệu thật).
pub fn write(out: &mut Vec<u8>, object: &Object) {
    match object {
        Object::Null => out.extend_from_slice(b"null"),
        Object::Boolean(value) => out.extend_from_slice(if *value { b"true" } else { b"false" }),
        Object::Integer(value) => out.extend_from_slice(value.to_string().as_bytes()),
        // `lopdf` giữ số thực ở `f32`: viết dạng ngắn nhất đọc lại ra đúng số đó (`1117.44`, không phải
        // `1117.4399` khi nới lên `f64`).
        Object::Real(value) if value.is_finite() => out.extend_from_slice(value.to_string().as_bytes()),
        Object::Real(_) => out.push(b'0'),
        Object::Name(bytes) => name(out, bytes),
        Object::String(bytes, _) => {
            out.push(b'<');
            out.extend_from_slice(hex_upper(bytes).as_bytes());
            out.push(b'>');
        }
        Object::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b' ');
                }
                write(out, item);
            }
            out.push(b']');
        }
        Object::Dictionary(dict) => {
            out.extend_from_slice(b"<<");
            for (key, value) in dict.iter() {
                name(out, key);
                out.push(b' ');
                write(out, value);
            }
            out.extend_from_slice(b">>");
        }
        Object::Reference(id) => out.extend_from_slice(format!("{} {} R", id.0, id.1).as_bytes()),
        Object::Stream(stream) => {
            let mut dict = stream.dict.clone();
            dict.set("Length", stream.content.len() as i64);
            write(out, &Object::Dictionary(dict));
            out.extend_from_slice(b"\nstream\n");
            out.extend_from_slice(&stream.content);
            out.extend_from_slice(b"\nendstream");
        }
    }
}

/// `D:yyyyMMddHHmmss+07'00'` theo giờ Việt Nam từ giây Unix.
pub fn pdf_date_vietnam(unix: i64) -> String {
    let (y, mo, d, h, mi, s) = vietnam_parts(unix);
    format!("D:{y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}+07'00'")
}

/// Năm, tháng, ngày, giờ, phút, giây theo giờ Việt Nam.
pub fn vietnam_parts(unix: i64) -> (i64, i64, i64, i64, i64, i64) {
    let secs = unix + i64::from(crate::chuc_nang::ky_so::core::hang_so::app::VIETNAM_UTC_OFFSET_SECONDS);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Dictionary;

    #[test]
    fn writes_objects() {
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name(b"Sig".to_vec()));
        dict.set("Name", text("Nguyễn A"));
        dict.set("Rect", vec![Object::Real(1.5), Object::Integer(2)]);
        dict.set("N a", Object::Reference((5, 1)));
        let mut out = Vec::new();
        write(&mut out, &Object::Dictionary(dict));
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "<</Type /Sig/Name <FEFF004E0067007500791EC5006E00200041>/Rect [1.5 2]/N#20a 5 1 R>>"
        );
        assert_eq!(real(12.0), "12");
        assert_eq!(real(-0.00001), "0");
        assert_eq!(real(595.276), "595.276");
    }

    #[test]
    fn vietnam_date() {
        // 2026-11-19 03:00:00 UTC.
        assert_eq!(pdf_date_vietnam(1_795_057_200), "D:20261119100000+07'00'");
    }
}
