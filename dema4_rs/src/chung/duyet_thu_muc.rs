//! Duyệt cây thư mục PDF theo thứ tự hiển thị (tên tự nhiên).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// So tên kiểu tự nhiên, không phân biệt hoa thường: cụm số so theo giá trị ("HS 2" trước "HS 10").
pub fn so_ten_tu_nhien(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let lay = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().filter(|c| c.is_ascii_digit()).copied() {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (m, n) = (lay(&mut x), lay(&mut y));
                let (m2, n2) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let o = m2.len().cmp(&n2.len()).then(m2.cmp(n2)).then(m.len().cmp(&n.len()));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Duyệt cây thư mục theo thứ tự hiển thị: trong mỗi thư mục, các PDF (tên tự nhiên) trước, rồi lần lượt từng
/// thư mục con (tên tự nhiên, đệ quy) — hết cây con của thư mục này mới sang thư mục kế. Đọc các thư mục song song
/// (jwalk, nhanh trên ổ mạng / Google Drive) nhưng trả kết quả đúng thứ tự; mỗi thư mục có PDF gọi `moi_thu_muc`
/// 1 lần ngay khi tới lượt để giao diện hiện dần. Bỏ thư mục ẩn / hệ thống (như màn Đếm), không theo symlink.
pub fn duyet_pdf_theo_cay(goc: &Path, dung: &AtomicBool, mut moi_thu_muc: impl FnMut(Vec<PathBuf>)) {
    let la_pdf = |ten: &std::ffi::OsStr| ten.to_string_lossy().to_lowercase().ends_with(".pdf");
    let duyet = jwalk::WalkDir::new(goc).skip_hidden(false).follow_links(false).process_read_dir(move |depth, _cha, _tt, con| {
        if depth.is_none() {
            return; // mục ảo của thư mục gốc
        }
        con.retain(|r| match r {
            Ok(e) if e.file_type.is_dir() => !crate::chung::pdf::dem::bo_qua_thu_muc(&e.file_name),
            Ok(e) => e.file_type.is_file() && la_pdf(&e.file_name),
            Err(_) => false,
        });
        con.sort_by(|a, b| match (a, b) {
            (Ok(a), Ok(b)) => a.file_type.is_dir().cmp(&b.file_type.is_dir()).then_with(|| so_ten_tu_nhien(&a.file_name.to_string_lossy(), &b.file_name.to_string_lossy())),
            _ => std::cmp::Ordering::Equal,
        });
    });
    let (mut lo, mut cha): (Vec<PathBuf>, Option<PathBuf>) = (Vec::new(), None);
    for muc in duyet {
        if dung.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let Ok(muc) = muc else { continue };
        if !muc.file_type().is_file() {
            continue;
        }
        let p = muc.path();
        if cha.as_deref() != p.parent() && !lo.is_empty() {
            moi_thu_muc(std::mem::take(&mut lo));
        }
        cha = p.parent().map(Path::to_path_buf);
        lo.push(p);
    }
    if !lo.is_empty() {
        moi_thu_muc(lo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duyet_cay_pdf_truoc_roi_thu_muc_con_ten_tu_nhien() {
        let goc = std::env::temp_dir().join(format!("dema4_duyet_cay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        for d in ["HS 10", "HS 2", "HS 2/con", ".an"] {
            std::fs::create_dir_all(goc.join(d)).unwrap();
        }
        for f in ["b.pdf", "a10.PDF", "a2.pdf", "HS 10/x.pdf", "HS 2/y.pdf", "HS 2/con/z.pdf", ".an/an.pdf", "HS 2/ghi.txt"] {
            std::fs::write(goc.join(f), b"").unwrap();
        }
        let mut lo = Vec::new();
        duyet_pdf_theo_cay(&goc, &AtomicBool::new(false), |ds| lo.push(ds.iter().map(|p| p.strip_prefix(&goc).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>()));
        assert_eq!(lo, vec![vec!["a2.pdf", "a10.PDF", "b.pdf"], vec!["HS 2/y.pdf"], vec!["HS 2/con/z.pdf"], vec!["HS 10/x.pdf"]]);
        let _ = std::fs::remove_dir_all(&goc);
    }
}
