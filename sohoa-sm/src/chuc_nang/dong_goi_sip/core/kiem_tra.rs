//! Quét thư mục đầu vào → danh sách hồ sơ sẵn sàng đóng gói, mỗi hồ sơ kèm văn bản (PDF + dòng Excel) và lỗi / cảnh báo.
//!
//! Ghép như `kssm.be`: mã định danh văn bản = tên file PDF (không đuôi); file Excel biên mục là file gần nhất (cùng
//! thư mục PDF, không có thì thư mục cha); hồ sơ = dòng sheet cấp gói có mã dài nhất mà `docId` bằng nó hoặc bắt đầu
//! bằng `mã + "."`. Khác bản web: văn bản không có dòng Excel là **lỗi** (bản web lặng lẽ đóng gói thiếu siêu dữ liệu),
//! lệch tổng số tài liệu hoặc thiếu văn bản so với Excel cũng là **lỗi**; lệch số trang là cảnh báo, cũng như tên file có ký tự ngoài `A-Z a-z 0-9 . _ -`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rayon::prelude::*;

use super::chuan::{LoaiGoi, TRUONG_VAN_BAN};
use super::excel::{self, BienMuc, Dong};
use super::gia_tri;
use super::pdf::{self, ThongTinPdf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MucDo {
    #[default]
    Dat,
    CanhBao,
    Loi,
}

#[derive(Debug, Clone, Default)]
pub struct VanBan {
    pub pdf: PathBuf,
    pub doc_id: String,
    pub thong_tin: Option<ThongTinPdf>,
    /// Dòng sheet Văn bản, giá trị đã chuẩn hoá theo [`TRUONG_VAN_BAN`].
    pub dong: Option<Dong>,
    pub loi: Vec<String>,
    pub canh_bao: Vec<String>,
}

impl VanBan {
    pub fn muc_do(&self) -> MucDo {
        if !self.loi.is_empty() {
            MucDo::Loi
        } else if !self.canh_bao.is_empty() {
            MucDo::CanhBao
        } else {
            MucDo::Dat
        }
    }

    pub fn ten_file(&self) -> String {
        self.pdf.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    }

    pub fn kich_thuoc(&self) -> u64 {
        std::fs::metadata(&self.pdf).map_or(0, |m| m.len())
    }
}

#[derive(Debug, Clone, Default)]
pub struct HoSo {
    /// `fileCode` (đã chuẩn hoá).
    pub ma: String,
    pub tieu_de: String,
    pub excel: PathBuf,
    /// Dòng sheet cấp gói, giá trị đã chuẩn hoá theo `loai.truong()`.
    pub dong: Dong,
    pub van_ban: Vec<VanBan>,
    pub loi: Vec<String>,
    pub canh_bao: Vec<String>,
}

impl HoSo {
    /// Mức nặng nhất của hồ sơ và các văn bản trong hồ sơ.
    pub fn muc_do(&self) -> MucDo {
        let rieng = if !self.loi.is_empty() {
            MucDo::Loi
        } else if !self.canh_bao.is_empty() {
            MucDo::CanhBao
        } else {
            MucDo::Dat
        };
        self.van_ban.iter().map(VanBan::muc_do).fold(rieng, MucDo::max)
    }

    pub fn so_trang(&self) -> usize {
        self.van_ban.iter().filter_map(|v| v.thong_tin.as_ref()).map(|t| t.so_trang).sum()
    }
}

#[derive(Debug, Clone, Default)]
pub struct KetQuaQuet {
    pub ho_so: Vec<HoSo>,
    /// PDF không thuộc hồ sơ nào (không có Excel / không khớp mã).
    pub le: Vec<VanBan>,
    /// Lỗi không gắn được với hồ sơ nào (file Excel hỏng, thiếu sheet…).
    pub loi_chung: Vec<String>,
    pub so_excel: usize,
    pub dung_giua_chung: bool,
}

/// Tiến độ quét: số PDF đã xem / tổng.
#[derive(Debug, Default)]
pub struct TienDoQuet {
    pub xong: AtomicUsize,
    pub tong: AtomicUsize,
}

fn la_excel(p: &Path) -> bool {
    let ten = p.file_name().map_or_else(String::new, |s| s.to_string_lossy().to_lowercase());
    !ten.starts_with("~$") && !ten.starts_with(super::goi::TEN_BAO_CAO) && [".xlsx", ".xlsm", ".xls"].iter().any(|d| ten.ends_with(d))
}

fn la_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Thu PDF + Excel trong cây thư mục (bỏ thư mục ẩn / hệ thống và thư mục `bo_qua`, vd thư mục kết quả).
fn thu_file(goc: &Path, bo_qua: Option<&Path>, dung: &AtomicBool, pdf: &mut Vec<PathBuf>, xls: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(goc) else { return };
    let mut con: Vec<(PathBuf, bool)> = rd.flatten().filter_map(|e| Some((e.path(), e.file_type().ok()?.is_dir()))).collect();
    con.sort_by(|a, b| crate::chung::duyet_thu_muc::so_ten_tu_nhien(&a.0.to_string_lossy(), &b.0.to_string_lossy()));
    for (p, la_thu_muc) in con {
        if dung.load(Ordering::Relaxed) {
            return;
        }
        if la_thu_muc {
            let ten = p.file_name().unwrap_or_default();
            if crate::chung::pdf::dem::bo_qua_thu_muc(ten) || bo_qua.is_some_and(|b| crate::chung::duong_dan::nam_trong(&p, b)) {
                continue;
            }
            thu_file(&p, bo_qua, dung, pdf, xls);
        } else if la_pdf(&p) {
            pdf.push(p);
        } else if la_excel(&p) {
            xls.push(p);
        }
    }
}

fn khoa(s: &str) -> String {
    crate::chung::duong_dan::nfc(s.trim()).to_lowercase()
}

/// Một file Excel đã đọc + giá trị đã chuẩn hoá.
struct ExcelDoc {
    duong_dan: PathBuf,
    bm: BienMuc,
    /// Lỗi giá trị theo từng dòng sheet cấp gói / sheet văn bản (cùng chỉ số với `bm.*.dong`).
    loi_goi: Vec<Vec<String>>,
    loi_vb: Vec<Vec<String>>,
}

fn doc_excel(p: &Path, loai: LoaiGoi) -> Result<ExcelDoc, String> {
    let mut bm = excel::doc(p, loai)?;
    let mut loi_goi = Vec::new();
    for d in &mut bm.goi.dong {
        let (gt, l) = gia_tri::kiem_dong(loai.truong(), &d.gia_tri);
        d.gia_tri = gt;
        loi_goi.push(l);
    }
    let mut loi_vb = Vec::new();
    for d in &mut bm.van_ban.dong {
        let (gt, l) = gia_tri::kiem_dong(TRUONG_VAN_BAN, &d.gia_tri);
        d.gia_tri = gt;
        loi_vb.push(l);
    }
    Ok(ExcelDoc { duong_dan: p.to_path_buf(), bm, loi_goi, loi_vb })
}

/// Hồ sơ (chỉ số dòng sheet cấp gói) chứa văn bản `doc_id`: mã dài nhất khớp; gói tài liệu rời lẻ chỉ có một dòng →
/// mọi văn bản thuộc dòng đó.
fn tim_ho_so(x: &ExcelDoc, loai: LoaiGoi, doc_id: &str) -> Option<usize> {
    let id = khoa(doc_id);
    let mut tot: Option<(usize, usize)> = None;
    for (i, d) in x.bm.goi.dong.iter().enumerate() {
        let ma = khoa(d.lay(loai.truong(), "fileCode"));
        if ma.is_empty() {
            continue;
        }
        if (id == ma || id.starts_with(&format!("{ma}."))) && tot.is_none_or(|(_, n)| ma.len() > n) {
            tot = Some((i, ma.len()));
        }
    }
    tot.map(|(i, _)| i).or_else(|| (loai == LoaiGoi::TaiLieuRoiLe && x.bm.goi.dong.len() == 1).then_some(0))
}

/// Quét `goc`. `bo_qua` = thư mục kết quả (không quét lại gói đã ghi). Xem PDF song song.
pub fn quet(goc: &Path, loai: LoaiGoi, bo_qua: Option<&Path>, dung: &AtomicBool, tien_do: &TienDoQuet) -> KetQuaQuet {
    let mut kq = KetQuaQuet::default();
    let (mut ds_pdf, mut ds_xls) = (Vec::new(), Vec::new());
    thu_file(goc, bo_qua, dung, &mut ds_pdf, &mut ds_xls);
    tien_do.tong.store(ds_pdf.len(), Ordering::Relaxed);

    // Excel: đọc hết, file không đúng mẫu ghi lỗi chung
    let mut cac_excel: Vec<ExcelDoc> = Vec::new();
    for p in &ds_xls {
        match doc_excel(p, loai) {
            Ok(x) => {
                for (bang, thieu) in [(&x.bm.goi.ten_sheet, &x.bm.goi.thieu_cot), (&x.bm.van_ban.ten_sheet, &x.bm.van_ban.thieu_cot)] {
                    if !thieu.is_empty() {
                        kq.loi_chung.push(format!("{} — sheet \"{bang}\" thiếu cột bắt buộc: {}", ten(p), thieu.join(", ")));
                    }
                }
                cac_excel.push(x);
            }
            Err(e) => kq.loi_chung.push(format!("{} — {e}", ten(p))),
        }
    }
    kq.so_excel = cac_excel.len();
    // Excel theo thư mục chứa (khoá chuẩn hoá)
    let mut excel_theo_tm: HashMap<String, usize> = HashMap::new();
    for (i, x) in cac_excel.iter().enumerate() {
        if let Some(cha) = x.duong_dan.parent() {
            excel_theo_tm.entry(khoa(&cha.to_string_lossy())).or_insert(i);
        }
    }

    // PDF: xem song song
    let thong_tin: Vec<Result<ThongTinPdf, String>> = ds_pdf
        .par_iter()
        .map(|p| {
            if dung.load(Ordering::Relaxed) {
                return Err("đã dừng".into());
            }
            let r = pdf::xem(p);
            tien_do.xong.fetch_add(1, Ordering::Relaxed);
            r
        })
        .collect();
    if dung.load(Ordering::Relaxed) {
        kq.dung_giua_chung = true;
    }

    // Ghép PDF → (excel, hồ sơ)
    let mut nhom: HashMap<(usize, usize), Vec<VanBan>> = HashMap::new();
    for (p, tt) in ds_pdf.into_iter().zip(thong_tin) {
        let doc_id = crate::chung::duong_dan::nfc(&p.file_stem().unwrap_or_default().to_string_lossy());
        let mut vb = VanBan { pdf: p.clone(), doc_id: doc_id.clone(), ..Default::default() };
        match tt {
            Ok(t) => vb.thong_tin = Some(t),
            Err(e) => vb.loi.push(e),
        }
        let cha = p.parent();
        let x = cha
            .and_then(|c| excel_theo_tm.get(&khoa(&c.to_string_lossy())))
            .or_else(|| cha.and_then(Path::parent).and_then(|c| excel_theo_tm.get(&khoa(&c.to_string_lossy()))))
            .copied();
        let Some(xi) = x else {
            vb.loi.push("Không có file Excel biên mục ở cùng thư mục hoặc thư mục cha".into());
            kq.le.push(vb);
            continue;
        };
        match tim_ho_so(&cac_excel[xi], loai, &doc_id) {
            Some(hi) => nhom.entry((xi, hi)).or_default().push(vb),
            None => {
                vb.loi.push(format!("Tên file không khớp mã hồ sơ nào trong {}", ten(&cac_excel[xi].duong_dan)));
                kq.le.push(vb);
            }
        }
    }

    // Dựng hồ sơ: mọi dòng sheet cấp gói của mọi Excel (cả dòng chưa có PDF — báo lỗi để người dùng thấy)
    for (xi, x) in cac_excel.iter().enumerate() {
        let tr = loai.truong();
        // Mã hồ sơ trùng trong cùng sheet
        let mut dem_ma: HashMap<String, usize> = HashMap::new();
        for d in &x.bm.goi.dong {
            *dem_ma.entry(khoa(d.lay(tr, "fileCode"))).or_default() += 1;
        }
        // Dòng văn bản theo docId
        let mut dong_vb: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, d) in x.bm.van_ban.dong.iter().enumerate() {
            dong_vb.entry(khoa(d.lay(TRUONG_VAN_BAN, "docId"))).or_default().push(i);
        }
        for (hi, d) in x.bm.goi.dong.iter().enumerate() {
            let ma = d.lay(tr, "fileCode").to_string();
            let mut hs = HoSo { ma: ma.clone(), tieu_de: d.lay(tr, "title").to_string(), excel: x.duong_dan.clone(), dong: d.clone(), ..Default::default() };
            hs.loi.extend(x.loi_goi[hi].iter().map(|l| format!("Dòng {} sheet \"{}\": {l}", d.so_dong, x.bm.goi.ten_sheet)));
            if dem_ma.get(&khoa(&ma)).copied().unwrap_or(0) > 1 {
                hs.loi.push(format!("Mã hồ sơ \"{ma}\" trùng nhiều dòng trong sheet \"{}\"", x.bm.goi.ten_sheet));
            }
            if ma.is_empty() {
                hs.ma = format!("(dòng {} — chưa có mã)", d.so_dong);
            }
            let mut vbs = nhom.remove(&(xi, hi)).unwrap_or_default();
            vbs.sort_by(|a, b| crate::chung::duyet_thu_muc::so_ten_tu_nhien(&a.doc_id, &b.doc_id));
            gan_dong_van_ban(&mut vbs, x, &dong_vb, loai, &ma);
            danh_gia_ho_so(&mut hs, &vbs, x, loai);
            hs.van_ban = vbs;
            kq.ho_so.push(hs);
        }
    }
    kq.ho_so.sort_by(|a, b| crate::chung::duyet_thu_muc::so_ten_tu_nhien(&a.ma, &b.ma));
    kq
}

fn ten(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |s| s.to_string_lossy().into_owned())
}

/// Gắn dòng sheet Văn bản cho từng PDF + lỗi / cảnh báo cấp văn bản.
fn gan_dong_van_ban(vbs: &mut [VanBan], x: &ExcelDoc, dong_vb: &HashMap<String, Vec<usize>>, loai: LoaiGoi, ma_ho_so: &str) {
    let mut dem_id: HashMap<String, usize> = HashMap::new();
    for v in vbs.iter() {
        *dem_id.entry(khoa(&v.doc_id)).or_default() += 1;
    }
    for v in vbs.iter_mut() {
        let k = khoa(&v.doc_id);
        if dem_id[&k] > 1 {
            v.loi.push(format!("Trùng tên file \"{}\" với file khác trong cùng hồ sơ", v.doc_id));
        }
        if !v.doc_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            v.canh_bao.push("Tên file có dấu cách / ký tự đặc biệt — nên chỉ dùng chữ không dấu, số, . _ -".into());
        }
        match dong_vb.get(&k).map(Vec::as_slice) {
            None | Some([]) => v.loi.push(format!("Không có dòng nào trong sheet \"{}\" có Mã định danh = \"{}\"", x.bm.van_ban.ten_sheet, v.doc_id)),
            Some(ds) => {
                let i = ds[0];
                let d = &x.bm.van_ban.dong[i];
                if ds.len() > 1 {
                    v.loi.push(format!("Mã định danh \"{}\" trùng ở {} dòng sheet \"{}\"", v.doc_id, ds.len(), x.bm.van_ban.ten_sheet));
                }
                v.loi.extend(x.loi_vb[i].iter().map(|l| format!("Dòng {}: {l}", d.so_dong)));
                if loai == LoaiGoi::HoSo {
                    let dc = d.lay(TRUONG_VAN_BAN, "docCode");
                    if !dc.is_empty() && !ma_ho_so.is_empty() {
                        if let Some(l) = gia_tri::kiem_doc_code(dc, ma_ho_so) {
                            v.loi.push(format!("Dòng {}: {l}", d.so_dong));
                        }
                    }
                }
                if let (Some(t), Ok(n)) = (&v.thong_tin, d.lay(TRUONG_VAN_BAN, "numberOfPage").parse::<usize>()) {
                    if t.so_trang != n {
                        v.canh_bao.push(format!("Excel ghi {n} trang, file PDF có {} trang", t.so_trang));
                    }
                }
                v.dong = Some(d.clone());
            }
        }
        if let Some(t) = &v.thong_tin {
            if !t.da_ky {
                v.canh_bao.push("Chưa ký số".into());
            }
            if t.pdf_a.is_none() {
                v.canh_bao.push("Không khai báo chuẩn PDF/A".into());
            }
            if t.co_anh && !t.co_chu {
                v.canh_bao.push("Bản scan chưa có lớp chữ (OCR)".into());
            }
            if t.so_trang == 0 {
                v.loi.push("File PDF không có trang nào".into());
            }
        }
    }
}

/// Lỗi / cảnh báo cấp hồ sơ. Lỗi (chặn đóng gói): không có PDF, lệch tổng số tài liệu, văn bản trong Excel thiếu PDF.
/// Cảnh báo: lệch tổng số trang.
fn danh_gia_ho_so(hs: &mut HoSo, vbs: &[VanBan], x: &ExcelDoc, loai: LoaiGoi) {
    let tr = loai.truong();
    if vbs.is_empty() {
        hs.loi.push("Không có file PDF nào thuộc hồ sơ này".into());
    }
    if let Ok(n) = hs.dong.lay(tr, "totalDoc").parse::<usize>() {
        if n != vbs.len() {
            hs.loi.push(format!("Excel ghi tổng số tài liệu {n}, tìm thấy {} file PDF", vbs.len()));
        }
    }
    if loai == LoaiGoi::HoSo {
        let tong: usize = vbs.iter().filter_map(|v| v.thong_tin.as_ref()).map(|t| t.so_trang).sum();
        if let Ok(n) = hs.dong.lay(tr, "numberOfPage").parse::<usize>() {
            if n != tong && !vbs.is_empty() {
                hs.canh_bao.push(format!("Excel ghi {n} trang, các file PDF có tổng {tong} trang"));
            }
        }
    }
    // Văn bản trong Excel thuộc hồ sơ (theo mã) nhưng không có PDF
    let ma = khoa(hs.dong.lay(tr, "fileCode"));
    if !ma.is_empty() {
        let co: std::collections::HashSet<String> = vbs.iter().map(|v| khoa(&v.doc_id)).collect();
        let thieu: Vec<String> = x
            .bm
            .van_ban
            .dong
            .iter()
            .map(|d| d.lay(TRUONG_VAN_BAN, "docId").to_string())
            .filter(|id| {
                let k = khoa(id);
                (k == ma || k.starts_with(&format!("{ma}."))) && !co.contains(&k)
            })
            .collect();
        if !thieu.is_empty() {
            let dau: Vec<&str> = thieu.iter().take(5).map(String::as_str).collect();
            let them = if thieu.len() > 5 { format!(" và {} văn bản khác", thieu.len() - 5) } else { String::new() };
            hs.loi.push(format!("{} văn bản có trong Excel nhưng không có file PDF: {}{them}", thieu.len(), dau.join(", ")));
        }
    }
}

