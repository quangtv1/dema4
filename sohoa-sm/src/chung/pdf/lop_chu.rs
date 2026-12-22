//! Lớp chữ của trang (chữ OCR ẩn của PDF 2 lớp, hoặc chữ thật) tách khỏi ảnh để phủ lên trang được vẽ lại thành ảnh
//! — trang ra vẫn tìm / chọn / chép chữ được như trang gốc.
//!
//! `tach` dùng redaction của MuPDF trên **bản mở riêng** của file nguồn (không đụng tài liệu dùng để ghép trang): phủ
//! cả trang, gỡ mọi ảnh (kể cả ảnh nội tuyến, ảnh trong Form) và nét vẽ, giữ nguyên chữ. MuPDF dựng lại nội dung +
//! `Resources` chỉ còn tài nguyên được dùng (font, Form đã tạo bản riêng), nên ghép sang PDF đích không kéo ảnh gốc
//! theo. Chữ ở tầng nội dung trang bị ép ẩn (`3 Tr`): ảnh mới đã mang phần nhìn thấy, chữ chỉ còn để tìm / chọn, và
//! chữ nằm trong vùng đã xoá không hiện lại.

use super::duyet_anh::{nhan, Ma6};
use mupdf::pdf::{PdfDocument, PdfGraftMap, PdfObject, PdfRedactImageMethod, PdfRedactLineArtMethod, PdfRedactOptions, PdfRedactTextMethod};

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// Độ sâu Form lồng nhau tối đa khi dò font.
const SAU_TOI_DA: u32 = 4;

/// Lớp chữ của 1 trang, còn nằm trong tài liệu đã tách (`doc_chu` của `tach`).
pub struct LopChu {
    /// Nội dung chỉ còn chữ (đã ép ẩn), toạ độ người dùng của trang gốc.
    noi_dung: Vec<u8>,
    tai_nguyen: Option<PdfObject>,
    /// `MediaBox` của trang gốc (khung Form).
    khung: Option<PdfObject>,
    /// Toạ độ người dùng → toạ độ hiển thị của trang gốc (điểm, gốc trên-trái, y xuống, gốc tại góc khung hiển thị).
    pub ctm: Ma6,
}

/// Trang `so` (từ 0) có font trong tài nguyên (trang hoặc Form lồng) — chỉ đọc cấu trúc, không dựng hình.
pub fn co_chu(doc: &PdfDocument, so: usize) -> bool {
    fn xet(res: &PdfObject, sau: u32) -> bool {
        if res.get_dict("Font").ok().flatten().and_then(|f| f.dict_len().ok()).unwrap_or(0) > 0 {
            return true;
        }
        if sau >= SAU_TOI_DA {
            return false;
        }
        let Some(ds) = res.get_dict("XObject").ok().flatten() else { return false };
        let Ok(it) = ds.dict_iter() else { return false };
        it.flatten().any(|(_, x)| {
            x.get_dict("Subtype").ok().flatten().and_then(|v| v.as_name().ok()).as_deref() == Some(b"Form".as_slice())
                && x.get_dict("Resources").ok().flatten().is_some_and(|r| xet(&r, sau + 1))
        })
    }
    doc.find_page(so as i32).ok().and_then(|t| t.get_dict_inheritable("Resources").ok().flatten()).is_some_and(|r| xet(&r, 0))
}

/// Tách lớp chữ trang `so` của `doc_chu` — **sửa `doc_chu` trong bộ nhớ** (gỡ ảnh / nét của trang), nên `doc_chu` phải
/// là bản mở riêng chỉ dùng để tách chữ. Trang không có font → `None`.
pub fn tach(doc_chu: &PdfDocument, so: usize) -> Result<Option<LopChu>, String> {
    if !co_chu(doc_chu, so) {
        return Ok(None);
    }
    let mut trang = doc_chu.load_pdf_page(so as i32).map_err(loi)?;
    let b = trang.bounds().map_err(loi)?;
    let m = trang.ctm().map_err(loi)?;
    trang.add_redact_annotation(mupdf::Rect::new(b.x0 - 1.0, b.y0 - 1.0, b.x1 + 1.0, b.y1 + 1.0)).map_err(loi)?;
    let chon = PdfRedactOptions {
        black_boxes: false,
        image_method: PdfRedactImageMethod::Remove,
        line_art: PdfRedactLineArtMethod::RemoveIfTouched,
        text: PdfRedactTextMethod::None,
    };
    trang.apply_redactions_with_options(chon).map_err(loi)?;
    let obj = trang.object();
    let mut nd = Vec::new();
    if let Some(c) = obj.get_dict("Contents").map_err(loi)? {
        if c.is_array().map_err(loi)? {
            for i in 0..c.len().map_err(loi)? {
                if let Some(s) = c.get_array(i as i32).map_err(loi)? {
                    nd.extend_from_slice(&s.read_stream().map_err(loi)?);
                    nd.push(b'\n');
                }
            }
        } else {
            nd = c.read_stream().map_err(loi)?;
        }
    }
    let ctm = [m.a, m.b, m.c, m.d, m.e - b.x0, m.f - b.y0].map(f64::from);
    Ok(Some(LopChu {
        noi_dung: ep_an(&nd),
        tai_nguyen: obj.get_dict_inheritable("Resources").map_err(loi)?,
        khung: obj.get_dict_inheritable("MediaBox").map_err(loi)?,
        ctm,
    }))
}

/// Dựng Form XObject của `lop` trong `dst`; `ghep` = bảng ghép từ `doc_chu` sang `dst` (font dùng chung chỉ chép 1 lần).
pub fn tao_form(dst: &mut PdfDocument, ghep: &mut PdfGraftMap, lop: &LopChu) -> Result<PdfObject, String> {
    let mut d = dst.new_dict().map_err(loi)?;
    d.dict_put("Type", dst.new_name("XObject").map_err(loi)?).map_err(loi)?;
    d.dict_put("Subtype", dst.new_name("Form").map_err(loi)?).map_err(loi)?;
    if let Some(k) = &lop.khung {
        d.dict_put("BBox", ghep.graft_object(k).map_err(loi)?).map_err(loi)?;
    }
    if let Some(r) = &lop.tai_nguyen {
        d.dict_put("Resources", ghep.graft_object(r).map_err(loi)?).map_err(loi)?;
    }
    let buf = mupdf::Buffer::from_bytes(&lop.noi_dung).map_err(loi)?;
    dst.add_stream(&buf, Some(&d), false).map_err(loi)
}

/// Ma trận đặt Form: toạ độ người dùng trang gốc → (hiển thị gốc) → `m_ra` (hiển thị gốc → trang ra).
pub fn ma_tran(lop: &LopChu, m_ra: Ma6) -> Ma6 {
    nhan(lop.ctm, m_ra)
}

fn la_trang(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn la_phan_cach(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

/// Hết token bắt đầu ở `i` (không phải khoảng trắng): chuỗi, chuỗi hex, `<<` / `>>`, tên, chú thích, dấu ngoặc, từ.
fn het_token(nd: &[u8], mut i: usize) -> usize {
    let n = nd.len();
    match nd[i] {
        b'%' => {
            while i < n && !matches!(nd[i], 10 | 13) {
                i += 1;
            }
        }
        b'(' => {
            let mut sau = 0usize;
            while i < n {
                match nd[i] {
                    b'\\' => i += 1,
                    b'(' => sau += 1,
                    b')' => {
                        sau -= 1;
                        if sau == 0 {
                            return i + 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        b'<' | b'>' if nd.get(i + 1) == Some(&nd[i]) => i += 2,
        b'<' => {
            while i < n && nd[i] != b'>' {
                i += 1;
            }
            i += 1;
        }
        b'/' => {
            i += 1;
            while i < n && !la_trang(nd[i]) && !la_phan_cach(nd[i]) {
                i += 1;
            }
        }
        b'[' | b']' | b'{' | b'}' | b')' | b'>' => i += 1,
        _ => {
            while i < n && !la_trang(nd[i]) && !la_phan_cach(nd[i]) {
                i += 1;
            }
        }
    }
    i.min(n)
}

/// Ép mọi chữ của nội dung `nd` thành ẩn: sau mỗi `BT` thêm `3 Tr`, toán hạng của mọi `Tr` đổi thành `3`. Chuỗi,
/// chuỗi hex, chú thích và dữ liệu ảnh nội tuyến được chép nguyên.
pub fn ep_an(nd: &[u8]) -> Vec<u8> {
    let mut ra = Vec::with_capacity(nd.len() + 64);
    // Vị trí (trong `ra`) của toán hạng số ngay trước — để thay khi gặp `Tr`
    let mut so_truoc: Option<(usize, usize)> = None;
    let mut i = 0;
    while i < nd.len() {
        if la_trang(nd[i]) {
            ra.push(nd[i]);
            i += 1;
            continue;
        }
        let dau = i;
        i = het_token(nd, i).max(dau + 1);
        let tu = &nd[dau..i];
        match tu {
            b"Tr" => {
                if let Some((a, b)) = so_truoc {
                    ra.splice(a..b, *b"3");
                }
                ra.extend_from_slice(tu);
            }
            b"BT" => ra.extend_from_slice(b"BT 3 Tr"),
            b"ID" => {
                // Dữ liệu ảnh nội tuyến (nhị phân): chép thô tới `EI` đứng riêng
                ra.extend_from_slice(tu);
                let mut j = i + 1;
                while j + 2 <= nd.len() && !(&nd[j..j + 2] == b"EI" && la_trang(nd[j - 1]) && nd.get(j + 2).is_none_or(|&c| la_trang(c))) {
                    j += 1;
                }
                let j = j.min(nd.len()).max(i);
                ra.extend_from_slice(&nd[i..j]);
                i = j;
            }
            _ => ra.extend_from_slice(tu),
        }
        let la_so = tu.iter().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+'));
        so_truoc = la_so.then(|| (ra.len() - tu.len(), ra.len()));
    }
    ra
}
