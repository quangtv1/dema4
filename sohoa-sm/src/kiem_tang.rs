//! Kiểm quy tắc phụ thuộc giữa các tầng (`docs/system-architecture.md` › Quy tắc phụ thuộc):
//! `app → chuc_nang/* → giao_dien → chung`, chức năng không dùng chức năng khác, `chung/` và `chuc_nang/*/core/`
//! không dùng giao diện.
//!
//! Đọc thẳng mã nguồn trong `src/`, tìm `crate::chuc_nang::<tên>` và `egui::` / `eframe::` / `rfd::` (bỏ phần sau `//`).
//! Các chỗ phạm quy tắc đang có được liệt kê trong `CHO_PHEP_*`: danh sách chỉ được **ngắn dần**. Thêm phụ thuộc
//! sai tầng mới → test hỏng; gỡ được một chỗ cũ → test cũng hỏng cho tới khi xoá dòng đó khỏi danh sách.
//! Màn Cấu hình (`chuc_nang/cau_hinh`) vẽ thân cấu hình của mọi chức năng nên được miễn (có chủ đích).

use std::collections::BTreeSet;
use std::path::Path;

/// `<file trong src/> -> <chức năng bị dùng>`: file ở `chung/`, `giao_dien/` dùng chức năng, hoặc chức năng dùng chức năng khác.
const CHO_PHEP_PHU_THUOC: &[&str] = &[
    "chuc_nang/boc_tach/core/chay.rs -> tach_van_ban",
    "chuc_nang/boc_tach/core/chuan_hoa.rs -> muc_luc",
    "chuc_nang/boc_tach/core/excel.rs -> muc_luc",
    "chuc_nang/boc_tach/core/loai_tai_lieu.rs -> muc_luc",
    "chuc_nang/boc_tach/core/ocr_document_ai.rs -> tach_van_ban",
    "chuc_nang/boc_tach/gui.rs -> tach_van_ban",
    "chuc_nang/boc_tach/gui/cau_hinh.rs -> cau_hinh",
    "chuc_nang/boc_tach/gui/cau_hinh/hop_profile.rs -> scan_canon",
    "chuc_nang/boc_tach/gui/cau_hinh/nguon.rs -> cau_hinh",
    "chuc_nang/boc_tach/gui/cau_hinh/profile.rs -> cau_hinh",
    "chuc_nang/boc_tach/gui/ket_qua.rs -> muc_luc",
    "chuc_nang/boc_tach/gui/ket_qua.rs -> tach_van_ban",
    "chuc_nang/boc_tach/gui/ket_qua/chay.rs -> scan_canon",
    "chuc_nang/boc_tach/gui/ket_qua/hop_rh.rs -> tach_van_ban",
    "chuc_nang/boc_tach/gui/nang_cao_nguon.rs -> tach_van_ban",
    "chuc_nang/dong_goi_sip/gui/kieu.rs -> xoa_ghim",
    "chuc_nang/ky_so/gui/chay_lo.rs -> scan_canon",
    "chuc_nang/ky_so/gui/kieu.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/core/tach.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/core/xoa_ghim_trang.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/gui/anh_ai.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/gui/loc_ho_so.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/gui/phong_to.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/gui/phong_to/ve_xoa_ghim.rs -> xoa_ghim",
    "chuc_nang/tach_van_ban/gui/phong_to/xoa_ghim.rs -> xoa_ghim",
    "chuc_nang/xoa_ghim/gui/tests.rs -> cau_hinh",
    "chuc_nang/xoa_ghim/gui/the_cau_hinh.rs -> cau_hinh",
    "chung/cau_hinh.rs -> boc_tach",
    "chung/cau_hinh.rs -> ky_so",
    "chung/cau_hinh.rs -> muc_luc",
    "chung/cau_hinh.rs -> tach_van_ban",
    "chung/kho.rs -> tach_van_ban",
    "chung/kho/tests.rs -> tach_van_ban",
    "chung/luu_tru_s3/s3.rs -> boc_tach",
    "chung/moc_sua.rs -> tach_van_ban",
    "chung/pdf/cat.rs -> tach_van_ban",
    "chung/phan_tich/doc_ma.rs -> tach_van_ban",
    "chung/phan_tich/dung_luong.rs -> tach_van_ban",
    "chung/phan_tich/huong_trang.rs -> tach_van_ban",
    "chung/tram.rs -> muc_luc",
    "chung/tram.rs -> tach_van_ban",
    "giao_dien/chu_de.rs -> xoa_ghim",
    "giao_dien/kho_dam_may/dang_nhap.rs -> boc_tach",
    "giao_dien/kho_dam_may/mo_hinh.rs -> boc_tach",
    "giao_dien/kho_dam_may/mo_hinh.rs -> cau_hinh",
    "giao_dien/kho_dam_may/sheet.rs -> cau_hinh",
    "giao_dien/kho_dam_may/thu_muc_drive.rs -> boc_tach",
    "giao_dien/loc_nang_cao.rs -> xoa_ghim",
    "giao_dien/man_dau.rs -> muc_luc",
    "giao_dien/rh.rs -> xoa_ghim",
];

/// File ở tầng không giao diện (`chung/`, `chuc_nang/*/core`) đang dùng egui.
const CHO_PHEP_GIAO_DIEN: &[&str] = &[
    // Luồng đồng bộ nền gọi `Context::request_repaint`; hướng gỡ: truyền callback thay Context
    "chuc_nang/boc_tach/core/sheet.rs",
];

/// Tên định danh ngay sau `tien_to` ở mọi chỗ trong dòng.
fn ten_sau<'a>(dong: &'a str, tien_to: &'a str) -> impl Iterator<Item = &'a str> {
    dong.match_indices(tien_to).map(move |(i, _)| {
        let sau = &dong[i + tien_to.len()..];
        let het = sau.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(sau.len());
        &sau[..het]
    })
}

/// Dòng có gọi thẳng egui / eframe / rfd (`egui::`, không tính tên ghép như `ui_egui::`).
fn dung_giao_dien(dong: &str) -> bool {
    ["egui::", "eframe::", "rfd::"].iter().any(|t| {
        dong.match_indices(t).any(|(i, _)| !dong[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    })
}

fn duyet(thu_muc: &Path, goc: &Path, ra: &mut Vec<(String, String)>) {
    let mut ds: Vec<_> = std::fs::read_dir(thu_muc).expect("đọc thư mục src").flatten().map(|m| m.path()).collect();
    ds.sort();
    for p in ds {
        if p.is_dir() {
            duyet(&p, goc, ra);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let ten = p.strip_prefix(goc).expect("trong src").to_string_lossy().replace('\\', "/");
            ra.push((ten, std::fs::read_to_string(&p).expect("đọc file nguồn")));
        }
    }
}

/// (phụ thuộc sai tầng, file không giao diện dùng egui) đang có trong mã nguồn.
fn quet() -> (BTreeSet<String>, BTreeSet<String>) {
    let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    duyet(&goc, &goc, &mut files);
    let (mut phu_thuoc, mut giao_dien) = (BTreeSet::new(), BTreeSet::new());
    for (ten, noi_dung) in &files {
        let phan: Vec<&str> = ten.split('/').collect();
        // Chức năng chứa file (None với chung/, giao_dien/); các thư mục khác (app/, main.rs…) không bị kiểm
        let chuc_nang = match phan.as_slice() {
            ["chung" | "giao_dien", ..] => None,
            ["chuc_nang", f] => Some(f.trim_end_matches(".rs")),
            ["chuc_nang", f, ..] => Some(*f),
            _ => continue,
        };
        if chuc_nang == Some("cau_hinh") {
            continue;
        }
        let khong_giao_dien = phan[0] == "chung" || matches!(phan.get(2), Some(&("core" | "core.rs")));
        for dong in noi_dung.lines() {
            let dong = dong.split("//").next().unwrap_or("");
            for dich in ten_sau(dong, "crate::chuc_nang::") {
                if Some(dich) != chuc_nang {
                    phu_thuoc.insert(format!("{ten} -> {dich}"));
                }
            }
            if khong_giao_dien && dung_giao_dien(dong) {
                giao_dien.insert(ten.clone());
            }
        }
    }
    (phu_thuoc, giao_dien)
}

/// Báo lỗi nếu mã nguồn và danh sách cho phép lệch nhau (thêm mới hoặc đã gỡ mà chưa xoá khỏi danh sách).
fn so_khop(ten_ds: &str, thuc_te: &BTreeSet<String>, cho_phep: &[&str]) -> Vec<String> {
    let cho_phep: BTreeSet<String> = cho_phep.iter().map(|s| s.to_string()).collect();
    let moi = thuc_te.difference(&cho_phep).map(|s| format!("  mới, sai tầng: {s}"));
    let cu = cho_phep.difference(thuc_te).map(|s| format!("  đã gỡ, xoá khỏi {ten_ds}: {s}"));
    moi.chain(cu).collect()
}

#[test]
fn phu_thuoc_giua_cac_tang_khong_tang_them() {
    let (phu_thuoc, giao_dien) = quet();
    let mut loi = so_khop("CHO_PHEP_PHU_THUOC", &phu_thuoc, CHO_PHEP_PHU_THUOC);
    loi.extend(so_khop("CHO_PHEP_GIAO_DIEN", &giao_dien, CHO_PHEP_GIAO_DIEN));
    assert!(
        loi.is_empty(),
        "Quy tắc tầng (docs/system-architecture.md): chuyển phần dùng chung xuống giao_dien/ hoặc chung/ thay vì thêm vào danh sách.\n{}",
        loi.join("\n")
    );
}

#[test]
fn bo_quet_nhan_dung_cach_viet() {
    assert_eq!(ten_sau("use crate::chuc_nang::xoa_ghim::core::x; crate::chuc_nang::muc_luc::y", "crate::chuc_nang::").collect::<Vec<_>>(), ["xoa_ghim", "muc_luc"]);
    assert!(dung_giao_dien("fn f(ctx: &egui::Context)"));
    assert!(dung_giao_dien("eframe::egui::Ui"));
    assert!(!dung_giao_dien("pdfcraft_ui_egui::x"));
}
