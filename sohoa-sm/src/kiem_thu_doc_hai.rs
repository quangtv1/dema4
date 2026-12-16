//! Bộ "đầu vào độc hại": chạy lõi xử lý một file của từng chức năng trên các PDF hỏng / dị dạng và đòi **không panic**
//! (trả lỗi thường là đúng). Gồm các file dựng sẵn trong test và mọi file trong `tests_data/doc_hai/`: mỗi lần sửa một
//! lỗi làm app sập vì một file cụ thể, chép file đó (đã bỏ dữ liệu riêng tư) vào thư mục này để lỗi không quay lại.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::chung::thu_nghiem::tao_pdf;

/// PDF hợp lệ 2 trang (dựng bằng `tao_pdf`) để làm hỏng theo nhiều cách.
fn pdf_lanh(thu_muc: &Path) -> Vec<u8> {
    let p = thu_muc.join("lanh.pdf");
    tao_pdf(&p, 2);
    std::fs::read(&p).expect("đọc PDF mẫu")
}

fn thay(goc: &[u8], cu: &str, moi: &str) -> Vec<u8> {
    String::from_utf8_lossy(goc).replacen(cu, moi, 1).into_bytes()
}

/// (tên, nội dung) các file dị dạng dựng sẵn.
fn file_dung_san(thu_muc: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let lanh = pdf_lanh(thu_muc);
    let mut rac = Vec::with_capacity(4096);
    let mut x: u32 = 0x9E37_79B9;
    for _ in 0..4096 {
        // Dãy giả ngẫu nhiên cố định (xorshift) để lần chạy nào cũng như nhau
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        rac.push(x as u8);
    }
    let mut dau_pdf_rac = b"%PDF-1.7\n".to_vec();
    dau_pdf_rac.extend(&rac);
    vec![
        ("rong.pdf", Vec::new()),
        ("chi_dau.pdf", b"%PDF-1.4\n".to_vec()),
        ("rac.pdf", rac),
        ("dau_pdf_rac.pdf", dau_pdf_rac),
        ("cut_nua.pdf", lanh[..lanh.len() / 2].to_vec()),
        ("cut_cuoi.pdf", lanh[..lanh.len() - 20].to_vec()),
        ("xref_sai.pdf", thay(&lanh, "startxref\n", "startxref\n9")),
        ("mediabox_0.pdf", thay(&lanh, "/MediaBox [0 0 595 842]", "/MediaBox [0 0 0 0]")),
        ("mediabox_am.pdf", thay(&lanh, "/MediaBox [0 0 595 842]", "/MediaBox [0 0 -595 -842]")),
        ("mediabox_thieu.pdf", thay(&lanh, "/MediaBox [0 0 595 842]", "/MediaBox [0 0]")),
        ("dem_trang_sai.pdf", thay(&lanh, "/Count 2", "/Count 9")),
        ("noi_dung_rac.pdf", thay(&lanh, "BT /F1 24 Tf", "q q q Q Q Q Q 1 0 0 cm cm Tj BT /F9 -1 Tf")),
        ("khong_co_trang.pdf", thay(&lanh, "/Type /Pages", "/Type /Khong")),
    ]
}

/// Mọi file trong `tests_data/doc_hai/` (thư mục có thể chưa có).
fn file_thu_thap() -> Vec<PathBuf> {
    let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data").join("doc_hai");
    let mut ds: Vec<PathBuf> = std::fs::read_dir(goc).map(|r| r.flatten().map(|m| m.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
    ds.sort();
    ds
}

/// Chạy lõi từng chức năng trên `p`; trả tên các bước bị panic.
fn buoc_bi_panic(p: &Path, ra: &Path) -> Vec<&'static str> {
    let khong_dung = AtomicBool::new(false);
    let buoc: [(&'static str, &dyn Fn()); 6] = [
        ("Đếm trang / phân tích dung lượng", &|| drop(crate::chung::phan_tich::dung_luong::doc_thong_tin_file(p))),
        ("Tách: cắt trang", &|| drop(crate::chung::pdf::cat::cat_bang_ghep(p, &[(1, 0), (2, 90)], &ra.join("cat.pdf")))),
        ("Xóa ghim: xuất", &|| {
            use crate::chuc_nang::xoa_ghim::core::{kho::CauHinhXuat, xu_ly::TuyChon, xuat::xoa_ghim_pdf};
            drop(xoa_ghim_pdf(p, &[], &TuyChon::default(), &CauHinhXuat::default(), &khong_dung))
        }),
        ("Ký số: liệt kê", &|| drop(crate::chuc_nang::ky_so::core::lo::liet_ke::doc_thong_tin(p))),
        ("Ký số: kiểm tra chữ ký", &|| {
            let bytes = std::fs::read(p).unwrap_or_default();
            drop(crate::chuc_nang::ky_so::core::kiem_tra::verify_pdf(&bytes, Default::default()))
        }),
        ("Đóng gói SIP: đọc PDF", &|| drop(crate::chuc_nang::dong_goi_sip::core::pdf::xem(p))),
    ];
    buoc.iter().filter(|(_, f)| catch_unwind(AssertUnwindSafe(f)).is_err()).map(|(ten, _)| *ten).collect()
}

#[test]
fn file_hong_khong_lam_panic_chuc_nang_nao() {
    let tam = std::env::temp_dir().join(format!("sohoa_doc_hai_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tam);
    std::fs::create_dir_all(&tam).expect("tạo thư mục tạm");
    let mut ds: Vec<PathBuf> = file_dung_san(&tam)
        .into_iter()
        .map(|(ten, noi_dung)| {
            let p = tam.join(ten);
            std::fs::write(&p, noi_dung).expect("ghi file thử");
            p
        })
        .collect();
    ds.extend(file_thu_thap());
    let loi: Vec<String> = ds
        .iter()
        .flat_map(|p| buoc_bi_panic(p, &tam).into_iter().map(move |b| format!("  {} — {b}", p.display())))
        .collect();
    let _ = std::fs::remove_dir_all(&tam);
    assert!(loi.is_empty(), "File hỏng làm panic (phải trả lỗi thường):\n{}", loi.join("\n"));
}
