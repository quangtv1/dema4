//! Tiện ích dùng chung cho test của nhiều module.

use std::path::Path;

/// PDF `so_trang` trang A4, mỗi trang chữ "Trang n" (nội dung khác nhau để so) — ghi tay đủ bảng xref.
pub(crate) fn tao_pdf(duong_dan: &Path, so_trang: usize) {
    let mut obj: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        String::new(), // Pages, điền sau
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let mut kids = Vec::new();
    for n in 1..=so_trang {
        let noi_dung = format!("BT /F1 24 Tf 72 720 Td (Trang {n}) Tj ET");
        obj.push(format!("<< /Length {} >>\nstream\n{noi_dung}\nendstream", noi_dung.len()));
        let so_noi_dung = obj.len();
        obj.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {so_noi_dung} 0 R >>"));
        kids.push(format!("{} 0 R", obj.len()));
    }
    obj[1] = format!("<< /Type /Pages /Kids [{}] /Count {so_trang} >>", kids.join(" "));
    let mut ra = b"%PDF-1.4\n".to_vec();
    let mut vi_tri = Vec::new();
    for (i, o) in obj.iter().enumerate() {
        vi_tri.push(ra.len());
        ra.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = ra.len();
    ra.extend(format!("xref\n0 {}\n0000000000 65535 f \n", obj.len() + 1).bytes());
    for v in vi_tri {
        ra.extend(format!("{v:010} 00000 n \n").bytes());
    }
    ra.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", obj.len() + 1).bytes());
    // Mỗi file tạo ra khác nội dung (dòng chú thích cuối, cùng độ dài): kho dữ liệu dùng chung cả máy khoá theo nội
    // dung — các test chạy song song không dùng chung dữ liệu. Cần 2 file giống hệt → chép file.
    static DEM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    ra.extend(format!("% dema4-thu {:010}-{:012}\n", std::process::id(), DEM.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).bytes());
    std::fs::write(duong_dan, ra).unwrap();
}
