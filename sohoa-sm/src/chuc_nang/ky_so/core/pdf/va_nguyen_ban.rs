//! Ghi đè một đối tượng **cũ** của file mà giữ nguyên từng byte phần không đổi.
//!
//! Khi thêm chữ ký phải ghi lại vài đối tượng cũ (trang để thêm `/Annots`, Catalog để thêm `/AcroForm`, …).
//! Ghi lại qua mô hình của `lopdf` làm đổi giá trị không liên quan: số thực chỉ giữ độ chính xác `f32`
//! (`1117.44` thành `1117.4399`), chuỗi đổi kiểu viết. Trình xem so từng bản cập nhật sẽ coi đó là "trang bị
//! sửa". Ở đây chỉ vá đúng khoá cần đổi lên **văn bản gốc** của đối tượng; phần còn lại chép y nguyên.
//!
//! Không vá được (cú pháp lạ, đối tượng là stream, có khoá bị bỏ) thì trả `None` để nơi gọi ghi lại như cũ.

use lopdf::{Object, ObjectId, xref::XrefEntry};

use super::doc::{self, PdfFile};

fn is_ws(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

fn is_delim(b: u8) -> bool {
    b"()<>[]{}/%".contains(&b)
}

/// Bỏ khoảng trắng và chú thích (`%` tới hết dòng).
fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() {
        if is_ws(b[i]) {
            i += 1;
        } else if b[i] == b'%' {
            while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                i += 1;
            }
        } else {
            break;
        }
    }
    i
}

/// Hết một từ thường (số, `true`, `null`, tên sau dấu `/`).
fn token_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && !is_ws(b[i]) && !is_delim(b[i]) {
        i += 1;
    }
    i
}

fn is_integer(t: &[u8]) -> bool {
    !t.is_empty() && t.iter().all(u8::is_ascii_digit)
}

/// Vị trí ngay sau giá trị PDF bắt đầu ở `i` (đã bỏ khoảng trắng đầu). `None`: cú pháp không hiểu được.
fn skip_value(b: &[u8], i: usize, depth: u32) -> Option<usize> {
    if depth > 64 {
        return None;
    }
    let i = skip_ws(b, i);
    match *b.get(i)? {
        b'<' if b.get(i + 1) == Some(&b'<') => {
            let mut j = i + 2;
            loop {
                j = skip_ws(b, j);
                if b.get(j..j + 2)? == b">>" {
                    return Some(j + 2);
                }
                if b[j] != b'/' {
                    return None;
                }
                j = skip_value(b, token_end(b, j + 1), depth + 1)?;
            }
        }
        b'<' => b[i..].iter().position(|c| *c == b'>').map(|p| i + p + 1),
        b'(' => {
            let (mut j, mut open) = (i + 1, 1u32);
            while open > 0 {
                match *b.get(j)? {
                    b'\\' => j += 1,
                    b'(' => open += 1,
                    b')' => open -= 1,
                    _ => {}
                }
                j += 1;
            }
            Some(j)
        }
        b'[' => {
            let mut j = i + 1;
            loop {
                j = skip_ws(b, j);
                if *b.get(j)? == b']' {
                    return Some(j + 1);
                }
                j = skip_value(b, j, depth + 1)?;
            }
        }
        b'/' => Some(token_end(b, i + 1)),
        _ => {
            let end = token_end(b, i);
            if end == i {
                return None;
            }
            // Tham chiếu gián tiếp `N G R` là ba từ.
            if is_integer(&b[i..end]) {
                let g = skip_ws(b, end);
                let g_end = token_end(b, g);
                let r = skip_ws(b, g_end);
                if is_integer(&b[g..g_end]) && b.get(r) == Some(&b'R') && b.get(r + 1).is_none_or(|c| is_ws(*c) || is_delim(*c)) {
                    return Some(r + 1);
                }
            }
            Some(end)
        }
    }
}

/// Tên PDF đã giải `#xx`.
fn decode_name(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let hex = |c: u8| char::from(c).to_digit(16);
        match (raw[i], raw.get(i + 1).copied().and_then(hex), raw.get(i + 2).copied().and_then(hex)) {
            (b'#', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Các khoá cấp một của từ điển `raw` kèm khoảng byte của giá trị, và vị trí `>>` đóng. `raw` phải là đúng
/// một từ điển (cho phép khoảng trắng quanh).
#[allow(clippy::type_complexity)]
fn dict_entries(raw: &[u8]) -> Option<(Vec<(Vec<u8>, usize, usize)>, usize)> {
    let mut j = skip_ws(raw, 0);
    if raw.get(j..j + 2)? != b"<<" {
        return None;
    }
    j += 2;
    let mut entries = Vec::new();
    loop {
        j = skip_ws(raw, j);
        if raw.get(j..j + 2)? == b">>" {
            return (skip_ws(raw, j + 2) == raw.len()).then_some((entries, j));
        }
        if raw[j] != b'/' {
            return None;
        }
        let key_end = token_end(raw, j + 1);
        let start = skip_ws(raw, key_end);
        let end = skip_value(raw, start, 1)?;
        entries.push((decode_name(&raw[j + 1..key_end]), start, end));
        j = end;
    }
}

fn serialized(o: &Object) -> Vec<u8> {
    let mut out = Vec::new();
    doc::write(&mut out, o);
    out
}

/// Vá `raw` (văn bản gốc của `old`) thành văn bản của `new`: chỉ đổi khoá có giá trị khác, thêm khoá mới vào
/// cuối từ điển, thêm phần tử mới vào cuối mảng. `None` khi không vá được.
pub fn patch(raw: &[u8], old: &Object, new: &Object) -> Option<Vec<u8>> {
    if old == new {
        return Some(raw.to_vec());
    }
    match (old, new) {
        (Object::Dictionary(o), Object::Dictionary(n)) => {
            if o.iter().any(|(k, _)| !n.has(k)) {
                return None;
            }
            let (entries, close) = dict_entries(raw)?;
            // Văn bản gốc phải có đúng các khoá mà `lopdf` đã đọc (khoá trùng thì không vá).
            if entries.len() != o.len() || entries.iter().any(|(k, _, _)| !o.has(k)) {
                return None;
            }
            let mut out = raw.to_vec();
            let mut added = Vec::new();
            let mut edits: Vec<(usize, usize, Vec<u8>)> = Vec::new();
            for (k, v) in n.iter() {
                match o.get(k) {
                    Ok(ov) if ov == v => {}
                    Ok(ov) => {
                        let (_, s, e) = entries.iter().find(|(name, _, _)| name == k)?;
                        edits.push((*s, *e, patch(&raw[*s..*e], ov, v).unwrap_or_else(|| serialized(v))));
                    }
                    Err(_) => {
                        doc::name(&mut added, k);
                        added.push(b' ');
                        doc::write(&mut added, v);
                    }
                }
            }
            // Sửa từ cuối lên đầu để các vị trí phía trước không bị xê dịch.
            out.splice(close..close, added);
            edits.sort_by_key(|(s, _, _)| std::cmp::Reverse(*s));
            for (s, e, bytes) in edits {
                out.splice(s..e, bytes);
            }
            Some(out)
        }
        (Object::Array(o), Object::Array(n)) if n.len() >= o.len() && n[..o.len()] == o[..] => {
            let start = skip_ws(raw, 0);
            let end = skip_value(raw, start, 1)?;
            if raw.get(start) != Some(&b'[') || skip_ws(raw, end) != raw.len() {
                return None;
            }
            let mut extra = Vec::new();
            for item in &n[o.len()..] {
                extra.push(b' ');
                doc::write(&mut extra, item);
            }
            let mut out = raw.to_vec();
            out.splice(end - 1..end - 1, extra);
            Some(out)
        }
        _ => None,
    }
}

/// Văn bản gốc của giá trị đối tượng `id` trong `bytes` (đối tượng thường hoặc nằm trong object stream).
/// `None` với stream, đối tượng không tìm thấy hoặc cú pháp không hiểu được.
pub fn raw_value(file: &PdfFile, bytes: &[u8], id: ObjectId) -> Option<Vec<u8>> {
    match *file.doc.reference_table.entries.get(&id.0)? {
        XrefEntry::Normal { offset, generation } if generation == id.1 => {
            let b = bytes.get(offset as usize..)?;
            let mut j = skip_ws(b, 0);
            for expected in [id.0.to_string(), id.1.to_string(), "obj".to_owned()] {
                let end = token_end(b, j);
                if b[j..end] != *expected.as_bytes() {
                    return None;
                }
                j = skip_ws(b, end);
            }
            let end = skip_value(b, j, 0)?;
            let after = skip_ws(b, end);
            (!b[after..].starts_with(b"stream")).then(|| b[j..end].to_vec())
        }
        XrefEntry::Compressed { container, .. } if id.1 == 0 => {
            let stream = file.doc.get_object((container, 0)).ok()?.as_stream().ok()?;
            let content = stream.decompressed_content().ok().unwrap_or_else(|| stream.content.clone());
            let count = usize::try_from(stream.dict.get(b"N").and_then(Object::as_i64).ok()?).ok()?;
            let first = usize::try_from(stream.dict.get(b"First").and_then(Object::as_i64).ok()?).ok()?;
            // Đầu stream: `N` cặp "số đối tượng  vị trí".
            let mut j = 0;
            let mut found = None;
            for _ in 0..count {
                let mut pair = [0usize; 2];
                for slot in &mut pair {
                    j = skip_ws(&content, j);
                    let end = token_end(&content, j);
                    *slot = std::str::from_utf8(content.get(j..end)?).ok()?.parse().ok()?;
                    j = end;
                }
                if pair[0] == id.0 as usize {
                    found = Some(pair[1]);
                }
            }
            let start = skip_ws(&content, first.checked_add(found?)?);
            let end = skip_value(&content, start, 0)?;
            Some(content[start..end].to_vec())
        }
        _ => None,
    }
}

/// Văn bản của đối tượng cũ `id` sau khi đổi thành `new`, giữ nguyên byte phần không đổi; `None` thì nơi gọi
/// ghi lại cả đối tượng.
pub fn patched_object(file: &PdfFile, bytes: &[u8], id: ObjectId, new: &Object) -> Option<Vec<u8>> {
    let old = file.doc.get_object(id).ok()?;
    let out = patch(&raw_value(file, bytes, id)?, old, new)?;
    // Kết quả phải vẫn là đúng một giá trị PDF.
    (skip_ws(&out, skip_value(&out, 0, 0)?) == out.len()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Dictionary;

    fn reference(n: u32) -> Object {
        Object::Reference((n, 0))
    }

    #[test]
    fn them_khoa_giu_nguyen_so_thuc_chuoi_va_chu_thich() {
        let raw = b"<< /Type /Page % trang 1\n/MediaBox [0 0 1117.44 595.275574] /Parent 2 0 R\n/Resources << /ExtGState << /G0 << /CA 0.30000001 >> >> >> /T (a\\)b(c)) /Na#6De <FEFF> >>";
        let mut old = Dictionary::new();
        old.set("Type", Object::Name(b"Page".to_vec()));
        old.set("MediaBox", vec![0.into(), 0.into(), Object::Real(1117.44), Object::Real(595.275_6)]);
        old.set("Parent", reference(2));
        old.set("Resources", Dictionary::new());
        old.set("T", Object::string_literal("a)b(c)"));
        old.set("Name", Object::String(vec![0xFE, 0xFF], lopdf::StringFormat::Hexadecimal));
        let mut new = old.clone();
        new.set("Annots", vec![reference(9)]);
        let out = patch(raw, &Object::Dictionary(old), &Object::Dictionary(new)).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with(&String::from_utf8_lossy(&raw[..raw.len() - 2]).into_owned()), "{text}");
        assert!(text.ends_with("/Annots [9 0 R]>>"), "{text}");
    }

    #[test]
    fn noi_mang_truc_tiep_va_va_tu_dien_long_nhau() {
        let raw = b"<</AcroForm<</Fields[ 5 0 R ]/DA(/Helv 0 Tf 0 g)/Q 1.50>>/Pages 2 0 R/Annots [4 0 R]>>";
        let mut form = Dictionary::new();
        form.set("Fields", vec![reference(5)]);
        form.set("DA", Object::string_literal("/Helv 0 Tf 0 g"));
        form.set("Q", Object::Real(1.5));
        let mut old = Dictionary::new();
        old.set("AcroForm", form.clone());
        old.set("Pages", reference(2));
        old.set("Annots", vec![reference(4)]);
        let mut new = old.clone();
        form.set("Fields", vec![reference(5), reference(8)]);
        form.set("SigFlags", 3);
        new.set("AcroForm", form);
        new.set("Annots", vec![reference(4), reference(9)]);
        let out = patch(raw, &Object::Dictionary(old), &Object::Dictionary(new)).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out),
            "<</AcroForm<</Fields[ 5 0 R  8 0 R]/DA(/Helv 0 Tf 0 g)/Q 1.50/SigFlags 3>>/Pages 2 0 R/Annots [4 0 R 9 0 R]>>"
        );
    }

    #[test]
    fn khong_va_khi_bo_khoa_hoac_van_ban_khong_khop() {
        let mut old = Dictionary::new();
        old.set("A", 1);
        old.set("B", 2);
        let mut fewer = Dictionary::new();
        fewer.set("A", 1);
        assert!(patch(b"<</A 1/B 2>>", &Object::Dictionary(old.clone()), &Object::Dictionary(fewer)).is_none());
        let mut new = old.clone();
        new.set("C", 3);
        // Văn bản gốc có khoá trùng: không biết khoá nào đang có hiệu lực nên không vá.
        assert!(patch(b"<</A 1/B 2/B 3>>", &Object::Dictionary(old.clone()), &Object::Dictionary(new.clone())).is_none());
        assert!(patch(b"<</A 1/B 2", &Object::Dictionary(old), &Object::Dictionary(new)).is_none());
    }

    #[test]
    fn nhan_ra_tham_chieu_va_so_lien_nhau_trong_mang() {
        // `1 2 3` là ba số, `1 0 R` là một tham chiếu.
        assert_eq!(skip_value(b"1 2 3", 0, 0), Some(1));
        assert_eq!(skip_value(b"1 0 R]", 0, 0), Some(5));
        assert_eq!(skip_value(b"1 0 Rx", 0, 0), Some(1));
        assert_eq!(skip_value(b"[1 0 R 2 0 R (a\\)) <</K[]>>]x", 0, 0), Some(28));
    }
}
