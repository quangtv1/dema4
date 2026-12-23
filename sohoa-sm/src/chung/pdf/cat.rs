//! Cắt PDF hồ sơ thành file văn bản: chép nguyên luồng ảnh scan (không nén lại), áp góc xoay bằng `/Rotate`.
//!
//! Có 2 cách, giữ cả hai để so ở bước thử (test `#[ignore]` đo trên mẫu 1):
//! - `cat_bang_ghep`: tạo PDF mới, ghép từng trang nguồn qua 1 bảng ghép (graft map) chung
//!   → tài nguyên dùng chung giữa các trang chỉ chép 1 lần;
//! - `cat_bang_xoa`: mở lại PDF nguồn, xoá các trang ngoài dải rồi lưu có dọn đối tượng thừa.

use crate::chung::cau_hinh::CauHinhNen;
use mupdf::pdf::{PdfDocument, PdfObject, PdfWriteOptions};
use std::path::Path;

/// Thuộc tính trang có thể kế thừa từ nút cha trong cây trang (PDF 1.7, mục 7.7.3.4).
const KHOA_KE_THUA: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// Góc `/Rotate` sau khi cộng thêm `goc` (theo chiều kim đồng hồ, bội của 90).
fn goc_moi(goc_cu: i32, goc: u16) -> i32 {
    (goc_cu + goc as i32).rem_euclid(360)
}

/// Tạo `dich` gồm các trang `trang` (1-based, đúng thứ tự, kèm góc xoay thêm) của `nguon`, chép nguyên luồng ảnh.
#[allow(dead_code)] // đường Tách đi qua `cat_bang_ghep_nen`; giữ làm đường chép nguyên cho test đối chiếu
pub fn cat_bang_ghep(nguon: &Path, trang: &[(usize, u16)], dich: &Path) -> Result<(), String> {
    cat_bang_ghep_nen(nguon, trang, dich, &CauHinhNen::TAT)
}

/// Như `cat_bang_ghep`, sau khi ghép xong áp `nen` cho ảnh scan (xem `nen_anh`). `nen` tắt → giống hệt `cat_bang_ghep`.
pub fn cat_bang_ghep_nen(nguon: &Path, trang: &[(usize, u16)], dich: &Path, nen: &CauHinhNen) -> Result<(), String> {
    cat_chung(nguon, trang, dich, None, nen, None, &|| {}).map(|_| ())
}

/// Cách sửa ảnh trang khi cắt: `can_sua(so)` cho biết trang gốc `so` (1-based) có cần sửa không; `sua` tính luồng ảnh mới
/// (chạy song song trên `pool`, mỗi luồng mở PDF nguồn riêng).
pub struct BoSuaTrang<'a> {
    pub pool: &'a rayon::ThreadPool,
    pub can_sua: &'a (dyn Fn(usize) -> bool + Sync),
    pub sua: &'a (dyn Fn(&PdfDocument, usize) -> Result<super::sua_anh::KetQuaTrang, String> + Sync),
}

/// Số trang cần sửa tính song song mỗi lô (mỗi trang giữ luồng ảnh đã sửa trong bộ nhớ tới khi ghép).
const LO_TRANG_SUA: usize = 10;

/// Như `cat_bang_ghep_nen`; trang `can_sua` được thay luồng ảnh theo `bo.sua` (chép-khi-sửa, không đụng trang khác),
/// rồi mới áp `nen` (ảnh đã xoá được nén tiếp, ảnh gốc đã bị loại khỏi file nên không sống lại).
/// Trả cảnh báo `(trang gốc, nội dung)` cho trang không sửa được (hoặc chỉ sửa một phần); trang đó vẫn được ghép nguyên.
/// `bao_trang` được gọi mỗi khi ghép xong 1 trang (tiến độ).
pub fn cat_bang_ghep_sua(nguon: &Path, trang: &[(usize, u16)], dich: &Path, bo: &BoSuaTrang, nen: &CauHinhNen, bao_trang: &(dyn Fn() + Sync)) -> Result<Vec<(usize, String)>, String> {
    cat_chung(nguon, trang, dich, Some(bo), nen, None, bao_trang).map(|(cb, _)| cb)
}

/// PDF 2 lớp: như `cat_bang_ghep_sua` (`bo` = `None` → không sửa ảnh), thêm: trang scan bỏ lớp chữ cũ, đọc lại bằng gói
/// mô hình `ma_goi` và phủ lớp chữ ẩn mới; trang sinh từ máy giữ nguyên. Trả (cảnh báo, số trang đã đọc chữ).
/// `bao_trang` được gọi mỗi khi xong 1 trang (tiến độ).
pub fn cat_bang_ghep_2_lop(nguon: &Path, trang: &[(usize, u16)], dich: &Path, bo: Option<&BoSuaTrang>, nen: &CauHinhNen, ma_goi: &str, bao_trang: &(dyn Fn() + Sync)) -> Result<(Vec<(usize, String)>, usize), String> {
    cat_chung(nguon, trang, dich, bo, nen, Some(ma_goi), bao_trang)
}

/// Đường cắt duy nhất: ghép trang → (nếu có `bo`) sửa ảnh → áp nén → lưu (dọn đối tượng thừa khi có sửa).
fn cat_chung(nguon: &Path, trang: &[(usize, u16)], dich: &Path, bo: Option<&BoSuaTrang>, nen: &CauHinhNen, ocr: Option<&str>, bao_trang: &(dyn Fn() + Sync)) -> Result<(Vec<(usize, String)>, usize), String> {
    use rayon::prelude::*;
    let duong = nguon.to_str().ok_or("đường dẫn không hợp lệ")?;
    let src = PdfDocument::open(duong).map_err(loi)?;
    let mut dst = PdfDocument::new();
    let mut ghep = dst.new_graft_map().map_err(loi)?;
    let mut canh_bao = Vec::new();
    let mut thu_tu = 0usize;
    let font = ocr.map(|_| super::lop_chu_ocr::FontLopChu::them(&mut dst)).transpose()?;
    let mut so_doc = 0usize;
    // Đọc chữ: lô = 2 × số luồng đọc chữ để luồng không ngồi chờ ở cuối lô
    let co_lo = if ocr.is_some() { LO_TRANG_SUA.max(2 * super::lop_chu_ocr::pool_doc_chu().current_num_threads()) } else { LO_TRANG_SUA };
    for lo in trang.chunks(co_lo) {
        // Đọc chữ trang scan của lô song song (mỗi luồng mở PDF nguồn riêng, giữ mô hình riêng)
        let mut doc_chu: std::collections::HashMap<usize, Result<Option<super::lop_chu_ocr::DocTrang>, String>> = match ocr {
            Some(ma) => super::lop_chu_ocr::pool_doc_chu().install(|| {
                lo.par_iter()
                    .map_init(
                        || PdfDocument::open(duong).map_err(loi),
                        |doc, &(so, goc)| (so, doc.as_ref().map_err(Clone::clone).and_then(|d| super::lop_chu_ocr::doc_trang_scan_nho(d, nguon, so - 1, goc, ma))),
                    )
                    .collect()
            }),
            None => Default::default(),
        };
        // Ghi bộ nhớ đọc chữ sau mỗi lô: tắt app giữa lệnh Tách không mất trang đã đọc
        if let Some(ma) = ocr {
            super::nho_lop_chu::luu(nguon, ma);
        }
        let can: Vec<usize> = bo.map_or_else(Vec::new, |bo| lo.iter().map(|&(so, _)| so).filter(|&so| (bo.can_sua)(so)).collect());
        let mut kq: std::collections::HashMap<usize, Result<super::sua_anh::KetQuaTrang, String>> = if let (false, Some(bo)) = (can.is_empty(), bo) {
            bo.pool.install(|| {
                can.par_iter()
                    .map_init(
                        || PdfDocument::open(duong).map_err(loi),
                        |doc, &so| (so, doc.as_ref().map_err(Clone::clone).and_then(|d| (bo.sua)(d, so))),
                    )
                    .collect()
            })
        } else {
            Default::default()
        };
        for &(so, goc) in lo {
            ghep_trang(&src, so - 1, &mut dst, &mut ghep, thu_tu, goc)?;
            match kq.remove(&so) {
                Some(Ok(k)) => {
                    canh_bao.extend(k.khong_sua.iter().map(|l| (so, l.to_string())));
                    if let Err(e) = super::sua_anh::ap_vao_trang(&mut dst, thu_tu, &k.luong) {
                        canh_bao.push((so, format!("không thay được luồng ảnh: {e}")));
                    }
                }
                Some(Err(e)) => canh_bao.push((so, format!("không xoá được: {e}"))),
                None => {}
            }
            match (doc_chu.remove(&so), &font) {
                (Some(Ok(Some(d))), Some(f)) => match super::lop_chu_ocr::thay_lop_chu(&mut dst, thu_tu, f, &d) {
                    Ok(()) => so_doc += 1,
                    Err(e) => canh_bao.push((so, format!("không ghi được lớp chữ mới: {e}"))),
                },
                (Some(Err(e)), _) => canh_bao.push((so, format!("không đọc được chữ: {e}"))),
                _ => {}
            }
            thu_tu += 1;
            bao_trang();
        }
    }
    if let Some(ma) = ocr {
        super::nho_lop_chu::luu(nguon, ma);
    }
    super::nen_anh::ap_nen_tai_lieu(&mut dst, nen)?;
    // Dọn đối tượng không còn ai trỏ tới: ảnh gốc (có vết ghim) đã ghép vào trước khi thay không được ở lại trong file
    let mut tuy_chon = PdfWriteOptions::default();
    if bo.is_some() || ocr.is_some() {
        tuy_chon.set_garbage_level(1);
    }
    dst.save_with_options(dich.to_str().ok_or("đường dẫn không hợp lệ")?, tuy_chon).map_err(loi)?;
    Ok((canh_bao, so_doc))
}

/// Chép nguyên trang `so` (từ 0) của `src` vào vị trí `thu_tu` của `dst` qua bảng ghép `ghep` (tài nguyên dùng chung
/// giữa các trang chỉ chép 1 lần), xoay thêm `goc`. Thuộc tính kế thừa từ cây trang được đặt thẳng vào trang mới.
pub(crate) fn ghep_trang(src: &PdfDocument, so: usize, dst: &mut PdfDocument, ghep: &mut mupdf::pdf::PdfGraftMap, thu_tu: usize, goc: u16) -> Result<(), String> {
    ghep_trang_khung(src, so, dst, ghep, thu_tu, goc, None)
}

/// Như `ghep_trang` (xoay thêm `goc`) và đặt khung hiển thị theo `khung` = `[x, y, rộng, cao]`: tỉ lệ của trang **sau khi xoay thêm `goc`**
/// (đúng cái người dùng thấy). Không vẽ lại — ảnh / chữ vector giữ nguyên, chỉ đổi `CropBox` / `MediaBox`.
/// Xem `hop_moi` về cách đổi khung sang toạ độ trang.
pub(crate) fn ghep_trang_cat(src: &PdfDocument, so: usize, dst: &mut PdfDocument, ghep: &mut mupdf::pdf::PdfGraftMap, thu_tu: usize, goc: u16, khung: [f64; 4]) -> Result<(), String> {
    ghep_trang_khung(src, so, dst, ghep, thu_tu, goc, Some(khung))
}

fn ghep_trang_khung(src: &PdfDocument, so: usize, dst: &mut PdfDocument, ghep: &mut mupdf::pdf::PdfGraftMap, thu_tu: usize, goc: u16, khung: Option<[f64; 4]>) -> Result<(), String> {
    let trang_nguon = src.find_page(so as i32).map_err(loi)?;
    let mut moi = dst.new_dict().map_err(loi)?;
    for cap in trang_nguon.dict_iter().map_err(loi)? {
        let (khoa, gia_tri) = cap.map_err(loi)?;
        // Annots ghép riêng (`ghep_chu_thich`): ghép thẳng kéo theo cả tài liệu nguồn qua `/P`
        if matches!(khoa.as_name().map_err(loi)?.as_slice(), b"Parent" | b"Annots") {
            continue;
        }
        moi.dict_put(khoa, ghep.graft_object(&gia_tri).map_err(loi)?).map_err(loi)?;
    }
    for khoa in KHOA_KE_THUA {
        if moi.get_dict(khoa).map_err(loi)?.is_none() {
            if let Some(v) = trang_nguon.get_dict_inheritable(khoa).map_err(loi)? {
                moi.dict_put(khoa, ghep.graft_object(&v).map_err(loi)?).map_err(loi)?;
            }
        }
    }
    if let Some(k) = khung {
        dat_khung(&trang_nguon, dst, &mut moi, goc, k)?;
    }
    dat_goc(dst, &mut moi, goc)?;
    let mut obj = dst.add_object(&moi).map_err(loi)?;
    if let Some(ds) = trang_nguon.get_dict("Annots").map_err(loi)? {
        let mang = ghep_chu_thich(&ds, dst, ghep, &obj)?;
        obj.dict_put("Annots", mang).map_err(loi)?;
    }
    dst.insert_page(thu_tu as i32, &obj).map_err(loi)
}

/// Khoá của chú thích trỏ sang đối tượng khác trong tài liệu nguồn: `P` (trang chứa → `Parent` → cây trang → mọi trang
/// và ảnh của file gốc), `Popup` / `Parent` / `IRT` (chú thích khác — cũng mang `P`). Ghép thẳng các khoá này làm mỗi
/// file tách chứa lại toàn bộ file gốc (ẩn nhưng vẫn chiếm dung lượng), nên không ghép mà nối lại trong trang mới.
const KHOA_CHU_THICH_TRO: [&[u8]; 4] = [b"P", b"Popup", b"Parent", b"IRT"];

/// Liên kết nhảy trang trong tài liệu (`/Dest`, hay `/A` kiểu GoTo): trỏ thẳng tới trang nguồn khác → ghép sẽ kéo cả
/// file gốc. Bỏ (trang đích thường không nằm trong văn bản tách; khung liên kết vẫn còn, chỉ không bấm nhảy được).
fn la_lien_ket_trang(ten: &[u8], gia_tri: &PdfObject) -> Result<bool, String> {
    Ok(match ten {
        b"Dest" => true,
        b"A" => gia_tri.get_dict("S").map_err(loi)?.and_then(|s| s.as_name().ok()).as_deref() == Some(b"GoTo".as_slice()),
        _ => false,
    })
}

/// Ghép danh sách chú thích `ds` của 1 trang nguồn sang trang mới `trang` (tham chiếu gián tiếp trong `dst`): mỗi chú
/// thích chép mọi khoá trừ `KHOA_CHU_THICH_TRO`, `P` trỏ về `trang`; `Popup` / `Parent` / `IRT` nối lại nếu đích nằm
/// cùng trang, khác thì bỏ (chỉ mất liên kết trả lời, hình chú thích giữ nguyên).
fn ghep_chu_thich(ds: &PdfObject, dst: &mut PdfDocument, ghep: &mut mupdf::pdf::PdfGraftMap, trang: &PdfObject) -> Result<PdfObject, String> {
    let ds = ds.resolve().map_err(loi)?.unwrap_or(ds.try_clone().map_err(loi)?);
    // (số đối tượng nguồn, chú thích nguồn, tham chiếu chú thích mới)
    let mut moi: Vec<(Option<i32>, PdfObject, PdfObject)> = Vec::new();
    for x in ds.array_iter().map_err(loi)? {
        let x = x.map_err(loi)?;
        let so = if x.is_indirect().map_err(loi)? { Some(x.as_indirect().map_err(loi)?) } else { None };
        let a = x.resolve().map_err(loi)?.unwrap_or(x);
        if !a.is_dict().map_err(loi)? {
            continue;
        }
        let mut d = dst.new_dict().map_err(loi)?;
        for cap in a.dict_iter().map_err(loi)? {
            let (khoa, gia_tri) = cap.map_err(loi)?;
            let ten = khoa.as_name().map_err(loi)?;
            if KHOA_CHU_THICH_TRO.contains(&ten.as_slice()) || la_lien_ket_trang(&ten, &gia_tri)? {
                continue;
            }
            d.dict_put(khoa, ghep.graft_object(&gia_tri).map_err(loi)?).map_err(loi)?;
        }
        d.dict_put("P", trang.try_clone().map_err(loi)?).map_err(loi)?;
        let r = dst.add_object(&d).map_err(loi)?;
        moi.push((so, a, r));
    }
    for i in 0..moi.len() {
        for khoa in ["Popup", "Parent", "IRT"] {
            let Some(dich) = moi[i].1.get_dict(khoa).map_err(loi)? else { continue };
            if !dich.is_indirect().map_err(loi)? {
                continue;
            }
            let so = dich.as_indirect().map_err(loi)?;
            if let Some(m) = moi.iter().find(|m| m.0 == Some(so)) {
                let tro = m.2.try_clone().map_err(loi)?;
                moi[i].2.try_clone().map_err(loi)?.dict_put(khoa, tro).map_err(loi)?;
            }
        }
    }
    let mut mang = dst.new_array().map_err(loi)?;
    for m in &moi {
        mang.array_push(m.2.try_clone().map_err(loi)?).map_err(loi)?;
    }
    Ok(mang)
}

/// Hộp trang `[x0, y0, x1, y1]` (đơn vị người dùng, y hướng lên), chuẩn hoá x0 < x1, y0 < y1; sai dạng → `None`.
type Hop = [f32; 4];

fn doc_hop(v: Option<PdfObject>) -> Option<Hop> {
    let v = v?;
    if v.len().ok()? != 4 {
        return None;
    }
    let mut s = [0f32; 4];
    for (i, o) in s.iter_mut().enumerate() {
        *o = v.get_array(i as i32).ok()??.as_float().ok()?;
    }
    let h = [s[0].min(s[2]), s[1].min(s[3]), s[0].max(s[2]), s[1].max(s[3])];
    (h[2] > h[0] && h[3] > h[1]).then_some(h)
}

fn giao_hop(a: Hop, b: Hop) -> Option<Hop> {
    let h = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (h[2] > h[0] && h[3] > h[1]).then_some(h)
}

/// Khung hiển thị gốc của trang (như MuPDF): `CropBox` ∩ `MediaBox` (thiếu `CropBox` → `MediaBox`; thiếu hoặc sai
/// `MediaBox` → Letter 612 × 792); giao rỗng → `MediaBox`.
pub(crate) fn hop_hien_thi(trang: &PdfObject) -> Result<Hop, String> {
    let media = doc_hop(trang.get_dict_inheritable("MediaBox").map_err(loi)?).unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let cat = doc_hop(trang.get_dict_inheritable("CropBox").map_err(loi)?);
    Ok(cat.and_then(|c| giao_hop(c, media)).unwrap_or(media))
}

/// Góc `/Rotate` hiệu lực của trang nguồn (kế thừa), làm tròn về bội 90 như MuPDF.
pub(crate) fn goc_nguon(trang: &PdfObject) -> Result<i32, String> {
    let r = trang.get_dict_inheritable("Rotate").map_err(loi)?.and_then(|v| v.as_int().ok()).unwrap_or(0);
    Ok(((r + 45).div_euclid(90) * 90).rem_euclid(360))
}

/// Hộp mới của trang trong toạ độ người dùng. `hop` = khung hiển thị gốc; trang hiện ra sau xoay tổng `tong` độ
/// (`/Rotate` sẵn có + xoay thêm); `k` = `[x, y, rộng, cao]` theo tỉ lệ trang đã hiện (gốc trên trái, y xuống).
/// Khung đổi ngược xoay `tong` về tỉ lệ của hộp chưa xoay (u, v, rộng, cao; gốc trên trái), rồi sang toạ độ trang.
/// Tỉ lệ không phụ thuộc `UserUnit` (MuPDF nhân khổ hiển thị với `UserUnit`, hộp vẫn tính theo đơn vị người dùng).
fn hop_moi(hop: Hop, tong: i32, k: [f64; 4]) -> Hop {
    let [fx, fy, fw, fh] = k.map(|v| v as f32);
    let (u, v, uw, vh) = match tong.rem_euclid(360) {
        90 => (fy, 1.0 - fx - fw, fh, fw),
        180 => (1.0 - fx - fw, 1.0 - fy - fh, fw, fh),
        270 => (1.0 - fy - fh, fx, fh, fw),
        _ => (fx, fy, fw, fh),
    };
    let (bw, bh) = (hop[2] - hop[0], hop[3] - hop[1]);
    let y1 = hop[3] - v * bh;
    [hop[0] + u * bw, y1 - vh * bh, hop[0] + (u + uw) * bw, y1]
}

fn mang_hop(doc: &PdfDocument, h: Hop) -> Result<PdfObject, String> {
    let mut a = doc.new_array().map_err(loi)?;
    for v in h {
        a.array_push(doc.new_real(v).map_err(loi)?).map_err(loi)?;
    }
    Ok(a)
}

/// Đặt `CropBox` = `MediaBox` = hộp mới cho trang `moi`; kẹp `TrimBox` / `BleedBox` / `ArtBox` của trang nguồn vào
/// hộp mới (rỗng sau khi kẹp → bỏ). `goc` = xoay thêm.
fn dat_khung(nguon: &PdfObject, doc: &PdfDocument, moi: &mut PdfObject, goc: u16, k: [f64; 4]) -> Result<(), String> {
    let hop = hop_moi(hop_hien_thi(nguon)?, goc_nguon(nguon)? + goc as i32, k);
    for khoa in ["CropBox", "MediaBox"] {
        moi.dict_put(khoa, mang_hop(doc, hop)?).map_err(loi)?;
    }
    for khoa in ["TrimBox", "BleedBox", "ArtBox"] {
        match doc_hop(nguon.get_dict(khoa).map_err(loi)?).and_then(|h| giao_hop(h, hop)) {
            Some(h) => moi.dict_put(khoa, mang_hop(doc, h)?).map_err(loi)?,
            None => moi.dict_delete(khoa).map_err(loi)?,
        }
    }
    Ok(())
}

/// Như `cat_bang_ghep` nhưng mở lại nguồn, xoá trang ngoài danh sách (giữ thứ tự gốc) rồi dọn đối tượng thừa.
#[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
pub fn cat_bang_xoa(nguon: &Path, trang: &[(usize, u16)], dich: &Path) -> Result<(), String> {
    let mut doc = PdfDocument::open(nguon.to_str().ok_or("đường dẫn không hợp lệ")?).map_err(loi)?;
    let tong = doc.page_count().map_err(loi)? as usize;
    let giu: std::collections::HashMap<usize, u16> = trang.iter().copied().collect();
    for so in (1..=tong).rev() {
        if !giu.contains_key(&so) {
            doc.delete_page(so as i32 - 1).map_err(loi)?;
        }
    }
    let mut con_lai: Vec<usize> = giu.keys().copied().collect();
    con_lai.sort_unstable();
    for (i, so) in con_lai.iter().enumerate() {
        let mut obj = doc.find_page(i as i32).map_err(loi)?;
        let goc = giu[so];
        if goc != 0 {
            let cu = obj.get_dict_inheritable("Rotate").map_err(loi)?.map(|v| v.as_int().unwrap_or(0)).unwrap_or(0);
            let moi = doc.new_int(goc_moi(cu, goc)).map_err(loi)?;
            obj.dict_put("Rotate", moi).map_err(loi)?;
        }
    }
    let mut tuy_chon = PdfWriteOptions::default();
    tuy_chon.set_garbage_level(2);
    doc.save_with_options(dich.to_str().ok_or("đường dẫn không hợp lệ")?, tuy_chon).map_err(loi)
}

fn dat_goc(doc: &PdfDocument, trang: &mut PdfObject, goc: u16) -> Result<(), String> {
    if goc == 0 {
        return Ok(());
    }
    let cu = trang.get_dict("Rotate").map_err(loi)?.map(|v| v.as_int().unwrap_or(0)).unwrap_or(0);
    let moi = doc.new_int(goc_moi(cu, goc)).map_err(loi)?;
    trang.dict_put("Rotate", moi).map_err(loi)
}

/// Băm luồng ảnh nhúng (dữ liệu nén thô) của 1 trang (1-based) — so nội dung trang mà không phụ thuộc cách ghi PDF.
#[cfg(test)]
pub(crate) fn hash_anh_trang(pdf: &Path, so: usize) -> Vec<u64> {
    use std::hash::{Hash, Hasher};
    let doc = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
    let trang = doc.find_page(so as i32 - 1).unwrap();
    let Some(tai_nguyen) = trang.get_dict_inheritable("Resources").unwrap() else { return Vec::new() };
    let Some(xobject) = tai_nguyen.get_dict("XObject").unwrap() else { return Vec::new() };
    let mut ds = Vec::new();
    for cap in xobject.dict_iter().unwrap() {
        let (_, anh) = cap.unwrap();
        if anh.get_dict("Subtype").unwrap().and_then(|v| v.as_name().ok()).as_deref() == Some(b"Image".as_slice()) {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            anh.read_raw_stream().unwrap().hash(&mut h);
            ds.push(h.finish());
        }
    }
    ds.sort_unstable();
    ds
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// PDF `n` trang, mỗi trang 1 ảnh giả 100 KB riêng; trang 1 có chú thích Ink (+ Popup) trỏ `/P` về trang như các
    /// trình sửa PDF ghi (tô trắng che ghim).
    fn pdf_co_chu_thich(f: &Path, n: usize) {
        let mut obj: Vec<Vec<u8>> = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(), Vec::new()];
        let mut kids = Vec::new();
        for i in 0..n {
            let du_lieu: Vec<u8> = (0..100_000u32).map(|k| (k.wrapping_mul(2654435761).wrapping_add(i as u32 * 7919) >> 13) as u8 | 1).collect();
            let mut anh = format!("<< /Type /XObject /Subtype /Image /Width 100 /Height 1000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n", du_lieu.len()).into_bytes();
            anh.extend(&du_lieu);
            anh.extend(b"\nendstream");
            obj.push(anh);
            let so_anh = obj.len();
            let nd = b"q 100 0 0 1000 0 0 cm /Im0 Do Q".to_vec();
            obj.push([format!("<< /Length {} >>\nstream\n", nd.len()).into_bytes(), nd, b"\nendstream".to_vec()].concat());
            let so_nd = obj.len();
            let so_trang = obj.len() + 1;
            let annots = if i == 0 { format!(" /Annots [{} 0 R {} 0 R {} 0 R]", so_trang + 1, so_trang + 2, so_trang + 3) } else { String::new() };
            obj.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 {so_anh} 0 R >> >> /Contents {so_nd} 0 R{annots} >>").into_bytes());
            kids.push(format!("{so_trang} 0 R"));
            if i == 0 {
                obj.push(format!("<< /Type /Annot /Subtype /Ink /Rect [10 10 60 60] /P {so_trang} 0 R /Popup {} 0 R /InkList [[20 20 40 40]] /C [1 1 1] >>", so_trang + 2).into_bytes());
                obj.push(format!("<< /Type /Annot /Subtype /Popup /Rect [300 700 400 800] /P {so_trang} 0 R /Parent {} 0 R >>", so_trang + 1).into_bytes());
                // Liên kết nhảy tới trang cuối: trang 1 chiếm 6 đối tượng (ảnh, nội dung, trang, 3 chú thích), trang sau 3 → trang cuối = 3n + 5
                obj.push(format!("<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /A << /S /GoTo /D [{} 0 R /Fit] >> >>", 3 * n + 5).into_bytes());
            }
        }
        obj[1] = format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes();
        let mut ra = b"%PDF-1.4\n".to_vec();
        let mut vi_tri = Vec::new();
        for (i, o) in obj.iter().enumerate() {
            vi_tri.push(ra.len());
            ra.extend(format!("{} 0 obj\n", i + 1).bytes());
            ra.extend(o);
            ra.extend(b"\nendobj\n");
        }
        let xref = ra.len();
        ra.extend(format!("xref\n0 {}\n0000000000 65535 f \n", obj.len() + 1).bytes());
        for v in vi_tri {
            ra.extend(format!("{v:010} 00000 n \n").bytes());
        }
        ra.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", obj.len() + 1).bytes());
        std::fs::write(f, ra).unwrap();
    }

    /// Chú thích trỏ `/P` về trang nguồn không được kéo cả file gốc (mọi trang + ảnh) vào file tách; chú thích vẫn còn,
    /// `/P` và Popup trỏ về trang mới.
    #[test]
    fn cat_trang_co_chu_thich_khong_keo_ca_file_goc() {
        let d = std::env::temp_dir().join(format!("dema4_cat_chu_thich_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (nguon, ra) = (d.join("goc.pdf"), d.join("ra.pdf"));
        pdf_co_chu_thich(&nguon, 20);
        let goc = std::fs::metadata(&nguon).unwrap().len();
        cat_bang_ghep(&nguon, &[(1, 0)], &ra).unwrap();
        let co = std::fs::metadata(&ra).unwrap().len();
        assert!(co * 5 < goc, "1/20 trang mà file ra {co} B so với gốc {goc} B");
        let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        assert_eq!(doc.page_count().unwrap(), 1);
        let trang = doc.find_page(0).unwrap();
        let ds = trang.get_dict("Annots").unwrap().unwrap();
        assert_eq!(ds.len().unwrap(), 3, "giữ Ink, Popup và Link");
        assert!(ds.get_array(2).unwrap().unwrap().get_dict("A").unwrap().is_none(), "bỏ hành động nhảy trang nguồn");
        let ink = ds.get_array(0).unwrap().unwrap();
        let p = ink.get_dict("P").unwrap().unwrap();
        assert!(p.is_indirect().unwrap(), "/P là tham chiếu tới trang");
        assert_eq!(p.get_dict("Type").unwrap().unwrap().as_name().unwrap(), b"Page");
        assert!(p.get_dict("Annots").unwrap().is_some(), "/P trỏ trang mới (trang có Annots đã ghép)");
        let popup = ink.get_dict("Popup").unwrap().unwrap();
        assert_eq!(popup.get_dict("Parent").unwrap().unwrap().as_indirect().unwrap(), ds.get_array(0).unwrap().unwrap().as_indirect().unwrap(), "Popup nối lại với Ink");
        let _ = trang;
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn goc_moi_cong_don_theo_vong() {
        assert_eq!(goc_moi(0, 90), 90);
        assert_eq!(goc_moi(270, 180), 90);
        assert_eq!(goc_moi(90, 270), 0);
    }

    /// Mẫu 1: L1_05_13 trang 1–9 phải trùng `pdf_vanban/L1_05_13_part1.pdf` của b3 (so băm ảnh từng trang);
    /// đo cả 2 cách cắt cho toàn bộ 211 dải của `ketqua_tach.txt`.
    #[test]
    #[ignore = "cần DEMA4_MAU_TACH (thư mục mẫu 1)"]
    fn cat_dai_trang_giu_nguyen_anh() {
        let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("đặt DEMA4_MAU_TACH");
        let nguon = mau.join("pdf_goc/L1_05_13.pdf");
        let b3 = mau.join("pdf_vanban/L1_05_13_part1.pdf");
        let tam = std::env::temp_dir().join("dema4_cat_thu");
        std::fs::create_dir_all(&tam).unwrap();
        let dai: Vec<(usize, u16)> = (1..=9).map(|t| (t, 0)).collect();
        for (ten, ham) in [("ghep", cat_bang_ghep as fn(&Path, &[(usize, u16)], &Path) -> Result<(), String>), ("xoa", cat_bang_xoa)] {
            let ra = tam.join(format!("part1_{ten}.pdf"));
            ham(&nguon, &dai, &ra).unwrap();
            for t in 1..=9 {
                assert_eq!(hash_anh_trang(&ra, t), hash_anh_trang(&b3, t), "{ten}: trang {t}");
                assert_eq!(hash_anh_trang(&ra, t), hash_anh_trang(&nguon, t), "{ten}: trang {t} khác nguồn");
            }
        }
        // Xoay: trang ra mang đúng /Rotate
        let ra = tam.join("xoay.pdf");
        cat_bang_ghep(&nguon, &[(1, 90), (2, 270)], &ra).unwrap();
        let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        let goc = |i| doc.find_page(i).unwrap().get_dict("Rotate").unwrap().unwrap().as_int().unwrap();
        assert_eq!((goc(0), goc(1)), (90, 270));

        // Đo 211 dải của b3 bằng 2 cách: thời gian + tổng dung lượng file ra
        let ketqua = std::fs::read_to_string(mau.join("ketqua_tach.txt")).unwrap();
        let dong: Vec<(String, usize, usize)> = ketqua
            .lines()
            .skip(1)
            .filter_map(|d| {
                let c: Vec<&str> = d.split('\t').collect();
                let (a, b) = c.get(2)?.split_once('-')?;
                Some((c[1].to_string(), a.parse().ok()?, b.parse().ok()?))
            })
            .collect();
        for (ten, ham) in [("ghep", cat_bang_ghep as fn(&Path, &[(usize, u16)], &Path) -> Result<(), String>), ("xoa", cat_bang_xoa)] {
            let t0 = Instant::now();
            let mut tong = 0u64;
            for (i, (file, a, b)) in dong.iter().enumerate() {
                let ra = tam.join(format!("{ten}_{i}.pdf"));
                let dai: Vec<(usize, u16)> = (*a..=*b).map(|t| (t, 0)).collect();
                ham(&mau.join("pdf_goc").join(file), &dai, &ra).unwrap();
                tong += std::fs::metadata(&ra).unwrap().len();
                std::fs::remove_file(&ra).ok();
            }
            println!("{ten}: {} part, {:.1} s, tổng {:.1} MB", dong.len(), t0.elapsed().as_secs_f64(), tong as f64 / 1e6);
        }
    }
}
