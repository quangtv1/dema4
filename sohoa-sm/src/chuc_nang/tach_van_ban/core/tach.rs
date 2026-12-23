//! Lệnh tách: từ hồ sơ + nhãn + góc xoay → ghi các văn bản PDF và dòng log `ketqua_tach.txt`.
//!
//! Thư mục ra `<cha>/<tên nguồn>_vanban` giữ nguyên cấu trúc thư mục nguồn và thêm 1 tầng thư mục hồ sơ:
//! `mau2/HOP 462/4766/4766.pdf` → `mau2_vanban/HOP 462/4766/4766/4766.1.pdf`.

use crate::chung::cau_hinh::CauHinhNen;
use crate::chung::pdf::cat::{cat_bang_ghep_nen, cat_bang_ghep_sua, BoSuaTrang};
use super::xoa_ghim_trang::{self, LanXoa};
use crate::chung::phan_tich::dung_luong::LOI_MAT_KHAU;
use super::cat_nang_cao::CatNangCao;
use super::dau_ra::{self, DauRa};
use super::nhan::{tinh_dai_theo_thu_tu, Nhan, Xoay};
use crate::chung::duong_dan::thu_muc_ra_hau_to;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const MAU_TEN_MAC_DINH: &str = "{hoso}.{n}";
pub const TIEU_DE_LOG: &str = "STT\tFile đầu vào\tDải trang\tFile đầu ra\tTrang trắng đã bỏ\tSố trang";

/// Thư mục ra: `<cha>/<tên nguồn>_vanban`; `cha` trống = cha của thư mục nguồn. Không được nằm trong nguồn.
pub fn thu_muc_ra(nguon: &Path, cha: Option<&Path>) -> Result<PathBuf, String> {
    thu_muc_ra_hau_to(nguon, cha, "_vanban")
}

/// Thẻ số đệm 0 trong mẫu: `{n3}` → 3 chữ số (001), `{n7}` → 7 chữ số (0000001)… Trả (thẻ, số chữ số) của thẻ đầu tiên.
fn the_so_dem(mau: &str) -> Option<(String, usize)> {
    (1..=9).map(|k| (format!("{{n{k}}}"), k)).find(|(the, _)| mau.contains(the.as_str()))
}

/// Mẫu tên văn bản phải có `{n}` hoặc `{nK}` (K = 1–9, đệm số 0) để các văn bản không trùng tên.
pub fn kiem_mau_ten(mau: &str) -> Result<(), String> {
    if mau.contains("{n}") || the_so_dem(mau).is_some() { Ok(()) } else { Err("mẫu tên văn bản phải có {n} hoặc {n3} / {n7}…".to_string()) }
}

/// Tên file văn bản (kèm `.pdf`) theo mẫu; ký tự không hợp lệ cho tên file thay bằng `_`.
pub fn ten_van_ban(mau: &str, ho_so: &str, n: usize) -> String {
    let mut ten = mau.replace("{hoso}", ho_so);
    for k in 1..=9 {
        ten = ten.replace(&format!("{{n{k}}}"), &format!("{n:0k$}"));
    }
    let ten = ten.replace("{n}", &n.to_string());
    let sach: String = ten.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
    format!("{sach}.pdf")
}

/// Tên file có phải 1 văn bản cũ sinh theo mẫu này không (để dọn part thừa của lần tách trước).
fn khop_mau(mau: &str, ho_so: &str, ten_file: &str) -> bool {
    let Some(goc) = ten_file.strip_suffix(".pdf") else { return false };
    let mau = mau.replace("{hoso}", ho_so);
    let (cho, rong) = the_so_dem(&mau).unwrap_or(("{n}".to_string(), 0));
    let Some((truoc, sau)) = mau.split_once(cho.as_str()) else { return false };
    let truoc: String = ten_van_ban(truoc, "", 0).trim_end_matches(".pdf").to_string();
    let sau: String = ten_van_ban(sau, "", 0).trim_end_matches(".pdf").to_string();
    let Some(giua) = goc.strip_prefix(&truoc).and_then(|x| x.strip_suffix(&sau)) else { return false };
    !giua.is_empty() && giua.bytes().all(|b| b.is_ascii_digit()) && (rong == 0 || giua.len() >= rong)
}

/// 1 hồ sơ cần tách: file PDF + nhãn + góc xoay (trang 1-based).
pub struct HoSoTach {
    pub pdf: PathBuf,
    pub nhan: BTreeMap<usize, Nhan>,
    pub xoay: BTreeMap<usize, Xoay>,
    /// Thứ tự trang người dùng đã đổi: số trang gốc theo vị trí. Rỗng = thứ tự gốc; không phải hoán vị đủ trang của
    /// file → bỏ qua (kèm cảnh báo).
    pub thu_tu: Vec<usize>,
    /// Id nội dung lúc lấy nhãn (`None` = không kiểm): file đã bị thay bản khác → không tách theo nhãn cũ.
    pub id: Option<(u64, u64)>,
}

/// Tuỳ chọn áp cho cả lô khi tách (mặc định = tách theo nhãn như thường).
#[derive(Debug, Clone)]
pub struct TuyChonTach {
    /// Lần xoá ghim theo từng hồ sơ (cùng chỉ số với `ho_so`; thiếu → hồ sơ không có lần xoá). Trang có lần xoá được sửa
    /// thẳng luồng ảnh; văn bản không trang nào bị xoá giữ nguyên đường chép cũ.
    pub xoa_ghim: Vec<Vec<LanXoa>>,
    /// Cắt nâng cao: chip dải trang áp cho mọi văn bản của mọi hồ sơ (rỗng = không áp).
    pub cat: CatNangCao,
    /// Nén ảnh scan sau khi xoá ghim (mặc định tắt: chép nguyên luồng ảnh).
    pub nen: CauHinhNen,
    /// Nơi ghi, số bắt đầu, giữ tên gốc (mặc định: mỗi hồ sơ một thư mục trong thư mục ra, như các bản trước).
    pub dau_ra: DauRa,
    /// Người dùng đã đồng ý ghi đè file gốc khi văn bản trùng đúng file gốc (kiểu Ghi đè luôn được phép).
    pub ghi_de_goc: bool,
    /// PDF 2 lớp: mã gói mô hình đọc chữ (rỗng = mô hình nhúng). Trang scan bỏ lớp chữ cũ, đọc lại và phủ lớp chữ mới;
    /// trang sinh từ máy giữ nguyên. `None` = tắt (giữ lớp chữ sẵn có).
    pub pdf_2_lop: Option<String>,
}

impl Default for TuyChonTach {
    fn default() -> Self {
        TuyChonTach { xoa_ghim: Vec::new(), cat: CatNangCao::default(), nen: CauHinhNen::TAT, dau_ra: DauRa::default(), ghi_de_goc: false, pdf_2_lop: None }
    }
}

impl TuyChonTach {
    fn xoa_ghim_cua(&self, i: usize) -> &[LanXoa] {
        self.xoa_ghim.get(i).map_or(&[], |v| v.as_slice())
    }
}

/// 1 dòng log (chưa có STT): văn bản đã ghi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DongLog {
    pub file_vao: PathBuf,
    pub tu: usize,
    pub den: usize,
    /// Trang gốc của dải theo thứ tự (gồm trang trắng bỏ) — ghi gọn vào log khi hồ sơ đã đổi thứ tự.
    pub trang_dai: Vec<usize>,
    pub file_ra: PathBuf,
    pub trang_bo: Vec<usize>,
    pub so_trang: usize,
    /// Dung lượng file ra (byte) — cho popup tiến độ, không ghi vào log.
    pub dung_luong: u64,
}

/// Tiến độ tách báo từ luồng nền về giao diện (các hồ sơ chạy song song nên sự kiện của nhiều hồ sơ xen nhau).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuKienTach {
    /// Bắt đầu ghi 1 văn bản (`ten` = tên file ra).
    BatDauVanBan { ho_so: usize, ten: String },
    /// Xong thêm `so` trang của văn bản đang ghi (báo từng trang khi ghép lại, cả văn bản khi chép nguyên). Tổng các lần
    /// báo của 1 văn bản = số trang của nó.
    XongTrang { ho_so: usize, so: usize },
    /// Ghi xong 1 văn bản.
    XongVanBan { ho_so: usize, so_trang: usize, dung_luong: u64 },
    /// Hồ sơ xong (kể cả lỗi): tổng trang / byte đã ghi của hồ sơ đó.
    XongHoSo { ho_so: usize, so_trang: usize, dung_luong: u64, loi: bool },
}

/// Hàm nhận tiến độ; `&|_| {}` khi không cần.
pub type BaoTienDo<'a> = &'a (dyn Fn(SuKienTach) + Sync);

#[derive(Debug, Default)]
pub struct KetQuaTach {
    pub dong: Vec<DongLog>,
    /// Hồ sơ lỗi: (file, lý do) — không chặn hồ sơ khác.
    pub loi: Vec<(PathBuf, String)>,
    /// Số hồ sơ chép nguyên file (không nhãn, không xoay).
    pub sao_nguyen: usize,
    pub canh_bao: Vec<String>,
    /// Part cũ của lần tách trước không xoá được (thường do đang mở trong trình xem PDF trên Windows).
    pub khong_xoa: Vec<PathBuf>,
}

/// Kết quả tách 1 hồ sơ: dòng log, có chép nguyên không, cảnh báo, part cũ không xoá được.
type KetQuaHoSo = (Vec<DongLog>, bool, Vec<String>, Vec<PathBuf>);

fn so_trang_pdf(pdf: &Path) -> Result<usize, String> {
    let doc = mupdf::pdf::PdfDocument::open(pdf.to_str().ok_or("đường dẫn không hợp lệ")?).map_err(|e| format!("không mở được: {e}"))?;
    // Có mật khẩu người dùng: MuPDF vẫn mở và đếm trang được nhưng luồng dữ liệu đọc ra là rác → file tách hỏng
    if doc.needs_password().map_err(|e| e.to_string())? {
        return Err(LOI_MAT_KHAU.into());
    }
    let so_trang = doc.page_count().map_err(|e| e.to_string())? as usize;
    crate::chung::pdf::kiem_tra::trang_hong(&doc, so_trang)?;
    Ok(so_trang)
}

/// Diễn giải vài lỗi hay gặp của MuPDF / hệ điều hành cho người dùng; lỗi khác giữ nguyên.
pub fn ro_loi(e: String) -> String {
    let t = e.to_lowercase();
    if t.contains("no objects found") || t.contains("cannot recognize") || t.contains("not a pdf") {
        "file hỏng hoặc không phải PDF".into()
    } else if t.contains("os error 206)") || t.contains("name too long") {
        format!("đường dẫn quá dài (Windows giới hạn 260 ký tự) — đặt thư mục lưu kết quả ngắn hơn · {e}")
    } else if t.contains("permission denied") || t.contains("access is denied") || t.contains("os error 5)") {
        format!("không có quyền ghi · {e}")
    } else if t.contains("no space left") || t.contains("os error 112)") || t.contains("os error 28)") {
        format!("ổ đĩa đầy · {e}")
    } else {
        e
    }
}

/// Chữ trong panic (để báo thành lỗi thường thay vì sập app).
/// Đuôi file tạm khi đang ghi 1 văn bản: ghi xong mới đổi tên thành `.pdf`, nên tắt app giữa chừng không để lại PDF cụt.
const DUOI_TAM: &str = ".tmp";

/// Tách 1 hồ sơ vào `thu_muc_ho_so` (theo kiểu Ghi ra, xem `dau_ra::thu_muc_van_ban`). Trả các dòng log + có chép
/// nguyên không.
fn tach_ho_so(ho_so: &HoSoTach, xoa_ghim: &[LanXoa], thu_muc_ho_so: &Path, mau: &str, tuy: &TuyChonTach, chi_so: usize, bao: BaoTienDo) -> Result<KetQuaHoSo, String> {
    let dr = &tuy.dau_ra;
    let ten_ho_so = ho_so.pdf.file_stem().ok_or("tên file không hợp lệ")?.to_string_lossy().into_owned();
    let so_trang = so_trang_pdf(&ho_so.pdf)?;
    if so_trang == 0 {
        return Ok((Vec::new(), false, vec![format!("{}: 0 trang, không có gì để tách", ho_so.pdf.display())], Vec::new()));
    }
    if let Some(&t) = ho_so.nhan.keys().chain(ho_so.xoay.keys()).filter(|&&t| t > so_trang).max() {
        return Err(format!("nhãn / góc xoay ở trang {t} nhưng hồ sơ chỉ có {so_trang} trang"));
    }
    let mut canh_bao_thu_tu = Vec::new();
    let thu_tu: Vec<usize> = if ho_so.thu_tu.is_empty() {
        (1..=so_trang).collect()
    } else if ho_so.thu_tu.len() == so_trang && super::thu_tu::la_hoan_vi(&ho_so.thu_tu) {
        ho_so.thu_tu.clone()
    } else {
        canh_bao_thu_tu.push(format!("{}: thứ tự trang đã lưu không khớp {so_trang} trang của file — tách theo thứ tự gốc", ho_so.pdf.display()));
        (1..=so_trang).collect()
    };
    let dai = tuy.cat.ap(tinh_dai_theo_thu_tu(&thu_tu, &ho_so.nhan, &ho_so.xoay));
    // Lần xoá áp vào trang vượt số trang file (dữ liệu của bản file khác) → bỏ cả lần xoá đó, báo
    let mut canh_bao_xoa = Vec::new();
    let xoa: Vec<LanXoa> = xoa_ghim
        .iter()
        .filter(|l| match l.trang.tap().last() {
            Some(&t) if t as usize > so_trang => {
                canh_bao_xoa.push(format!("{}: lần xoá ghim áp trang {t} nhưng hồ sơ chỉ có {so_trang} trang — bỏ qua lần xoá đó", ho_so.pdf.display()));
                false
            }
            _ => true,
        })
        .cloned()
        .collect();
    let co_xoa = |so: usize| xoa_ghim_trang::co_xoa_trang(&xoa, so as u32);
    let mut co_van_ban_xoa = false;
    std::fs::create_dir_all(thu_muc_ho_so).map_err(|e| format!("không tạo được thư mục {}: {e}", thu_muc_ho_so.display()))?;
    let mut dong = Vec::new();
    let mut da_ghi = std::collections::HashSet::new();
    let tong_vb = dai.van_ban.len();
    // PDF 2 lớp: hồ sơ nguyên vẹn chỉ toàn trang sinh từ máy vẫn chép nguyên như khi tắt
    let ocr = tuy.pdf_2_lop.as_deref().filter(|_| !dai.nguyen_ven || crate::chung::pdf::lop_chu_ocr::co_trang_scan(&ho_so.pdf));
    let ghi_lop_chu = |kq: Result<(Vec<(usize, String)>, usize), String>, canh_bao_xoa: &mut Vec<String>| {
        kq.map(|(cb, _)| canh_bao_xoa.extend(cb.into_iter().map(|(so, nd)| format!("{}: trang {so}: {nd}", ho_so.pdf.display()))))
    };
    for vb in &dai.van_ban {
        let ten = dau_ra::ten_file(mau, &ho_so.pdf, vb.so, tong_vb, dr);
        let ra = thu_muc_ho_so.join(&ten);
        let tam = thu_muc_ho_so.join(format!("{ten}{DUOI_TAM}"));
        let la_goc = dau_ra::khoa(&ra) == dau_ra::khoa(&ho_so.pdf);
        // Đích là chính file gốc: không đổi gì thì giữ nguyên; có đổi thì chỉ ghi khi kiểu Ghi đè / người dùng đã đồng ý
        let giu_nguyen = la_goc && dai.nguyen_ven && ocr.is_none() && !vb.trang_giu.iter().any(|&(so, _)| co_xoa(so));
        if la_goc && !giu_nguyen && !(dr.ghi_ra == dau_ra::GhiRa::GhiDe || tuy.ghi_de_goc) {
            return Err(format!("văn bản {} trùng đúng file gốc — chọn Ghi ra = Ghi đè hoặc đổi mẫu tên", ra.display()));
        }
        bao(SuKienTach::BatDauVanBan { ho_so: chi_so, ten: ten.clone() });
        // Trang đã báo của văn bản này: phần còn lại báo nốt khi văn bản xong
        let da_bao = std::sync::atomic::AtomicUsize::new(0);
        let bao_trang = || {
            da_bao.fetch_add(1, Ordering::Relaxed);
            bao(SuKienTach::XongTrang { ho_so: chi_so, so: 1 });
        };
        let bao_not = || bao(SuKienTach::XongTrang { ho_so: chi_so, so: vb.trang_giu.len().saturating_sub(da_bao.load(Ordering::Relaxed)) });
        let ghi = if giu_nguyen {
            // Đích là chính file gốc và không đổi gì: giữ nguyên, không ghi
            let dung_luong = std::fs::metadata(&ra).map(|m| m.len()).unwrap_or(0);
            bao_not();
            bao(SuKienTach::XongVanBan { ho_so: chi_so, so_trang: vb.trang_giu.len(), dung_luong });
            da_ghi.insert(ten);
            dong.push(DongLog { file_vao: ho_so.pdf.clone(), tu: vb.tu, den: vb.den, trang_dai: vb.trang_dai.clone(), file_ra: ra, trang_bo: vb.bo.clone(), so_trang: vb.trang_giu.len(), dung_luong });
            continue;
        } else if vb.trang_giu.iter().any(|&(so, _)| co_xoa(so)) {
            co_van_ban_xoa = true;
            // Bộ nhớ dùng chung với Xóa ghim: mỗi trang đang sửa xin phần ước tính (ảnh cỡ trang 300 dpi × 3 bản) trước khi
            // giải mã, đợi khi tổng đang dùng của cả tiến trình vượt ngân sách theo RAM.
            let sua = |doc: &mupdf::pdf::PdfDocument, so: usize| {
                let (w, h) = crate::chung::pdf::sua_anh::kich_thuoc_hien_thi(doc, so)?;
                let _phan = crate::chung::gioi_han::toan_cuc().xin(crate::chung::gioi_han::byte_trang_nghieng((w / 72.0 * 300.0) as usize, (h / 72.0 * 300.0) as usize));
                xoa_ghim_trang::sua_trang(doc, so, &xoa)
            };
            let bo = BoSuaTrang { pool: crate::chuc_nang::xoa_ghim::core::xuat::pool(), can_sua: &co_xoa, sua: &sua };
            let kq = match ocr {
                Some(ma) => crate::chung::pdf::cat::cat_bang_ghep_2_lop(&ho_so.pdf, &vb.trang_giu, &tam, Some(&bo), &tuy.nen, ma, &bao_trang),
                None => cat_bang_ghep_sua(&ho_so.pdf, &vb.trang_giu, &tam, &bo, &tuy.nen, &bao_trang).map(|cb| (cb, 0)),
            };
            ghi_lop_chu(kq, &mut canh_bao_xoa).map_err(|e| format!("không ghi được {}: {e}", ra.display()))
        } else if let Some(ma) = ocr {
            let kq = crate::chung::pdf::cat::cat_bang_ghep_2_lop(&ho_so.pdf, &vb.trang_giu, &tam, None, &tuy.nen, ma, &bao_trang);
            ghi_lop_chu(kq, &mut canh_bao_xoa).map_err(|e| format!("không ghi được {}: {e}", ra.display()))
        } else if dai.nguyen_ven {
            // Không nhãn, không xoay: chép từng byte (giữ cả chữ ký số), không ghi lại bằng MuPDF
            std::fs::copy(&ho_so.pdf, &tam).map(|_| ()).map_err(|e| format!("không chép được {}: {e}", ra.display()))
        } else {
            cat_bang_ghep_nen(&ho_so.pdf, &vb.trang_giu, &tam, &tuy.nen).map_err(|e| format!("không ghi được {}: {e}", ra.display()))
        };
        if let Err(e) = ghi.and_then(|_| std::fs::rename(&tam, &ra).map_err(|e| format!("không đổi tên file tạm thành {}: {e}", ra.display()))) {
            let _ = std::fs::remove_file(&tam);
            return Err(e);
        }
        let dung_luong = std::fs::metadata(&ra).map(|m| m.len()).unwrap_or(0);
        bao_not();
        bao(SuKienTach::XongVanBan { ho_so: chi_so, so_trang: vb.trang_giu.len(), dung_luong });
        da_ghi.insert(ten);
        dong.push(DongLog { file_vao: ho_so.pdf.clone(), tu: vb.tu, den: vb.den, trang_dai: vb.trang_dai.clone(), file_ra: ra, trang_bo: vb.bo.clone(), so_trang: vb.trang_giu.len(), dung_luong });
    }
    // Dọn văn bản cũ của lần tách trước không còn sinh ra (chỉ file khớp mẫu tên đang áp) và file tạm bỏ dở. Thư mục
    // dùng chung (cạnh gốc, theo hộp, dồn chung) chỉ dọn file tạm: file khớp mẫu ở đó có thể là của hồ sơ khác / file gốc.
    let mut khong_xoa = Vec::new();
    let mau_hs = dau_ra::mau_cua(mau, &ho_so.pdf);
    let don_thua = dr.ghi_ra.thu_muc_rieng();
    if let Ok(ds) = std::fs::read_dir(thu_muc_ho_so) {
        for muc in ds.flatten() {
            let ten = muc.file_name().to_string_lossy().into_owned();
            let tam_cu = ten.strip_suffix(DUOI_TAM).is_some_and(|goc| da_ghi.contains(goc) || khop_mau(&mau_hs, &ten_ho_so, goc));
            let thua = don_thua && !da_ghi.contains(&ten) && khop_mau(&mau_hs, &ten_ho_so, &ten) && dau_ra::khoa(&muc.path()) != dau_ra::khoa(&ho_so.pdf);
            if (tam_cu || thua) && std::fs::remove_file(muc.path()).is_err() {
                khong_xoa.push(muc.path());
            }
        }
    }
    khong_xoa.sort();
    let mut canh_bao = canh_bao_thu_tu;
    canh_bao.extend(dai.canh_bao.iter().map(|c| format!("{}: {c}", ho_so.pdf.display())));
    canh_bao.extend(canh_bao_xoa);
    Ok((dong, dai.nguyen_ven && !co_van_ban_xoa && ocr.is_none(), canh_bao, khong_xoa))
}

/// Mỗi hồ sơ đang tách ước giữ trong RAM chừng này lần dung lượng file (PDF đích + luồng ảnh đọc ra để nén).
const HE_SO_RAM_HO_SO: u64 = 6;
/// Phần tối thiểu mỗi hồ sơ xin.
const RAM_TOI_THIEU_HO_SO: u64 = 32 << 20;

fn byte_uoc_tinh(pdf: &Path) -> u64 {
    std::fs::metadata(pdf).map_or(0, |m| m.len()).saturating_mul(HE_SO_RAM_HO_SO).max(RAM_TOI_THIEU_HO_SO)
}

/// Bộ đếm RAM riêng của Tách (khác bộ của Xóa ghim: mỗi luồng chỉ giữ 1 phần của mỗi bộ nên không khoá chéo).
fn gioi_han_tach() -> &'static crate::chung::gioi_han::GioiHan {
    use crate::chung::gioi_han;
    static GH: std::sync::OnceLock<gioi_han::GioiHan> = std::sync::OnceLock::new();
    GH.get_or_init(|| gioi_han::GioiHan::moi(gioi_han::ngan_sach()))
}

/// Pool luồng riêng của Tách: nửa số nhân (tối đa 8) thay cho pool chung = mọi nhân, để đỉnh RAM có giới hạn.
fn pool_tach() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(crate::chuc_nang::xoa_ghim::core::xuat::so_luong()).thread_name(|i| format!("tach-{i}")).build().expect("tạo luồng Tách"))
}

/// Tách mọi hồ sơ (song song theo hồ sơ). `nguon` = thư mục đầu vào (để giữ cấu trúc thư mục con), `ra` = thư mục ra.
/// `bao` nhận tiến độ từng văn bản / hồ sơ; `dung` bật → bỏ các hồ sơ chưa bắt đầu.
pub fn tach_thu_muc(nguon: &Path, ra: &Path, ho_so: &[HoSoTach], mau: &str, dung: &AtomicBool, bao: BaoTienDo) -> Result<KetQuaTach, String> {
    tach_thu_muc_voi(nguon, ra, ho_so, mau, dung, bao, &TuyChonTach::default())
}

/// Như `tach_thu_muc`, thêm `tuy` (lần xoá ghim theo hồ sơ, cắt nâng cao).
pub fn tach_thu_muc_voi(nguon: &Path, ra: &Path, ho_so: &[HoSoTach], mau: &str, dung: &AtomicBool, bao: BaoTienDo, tuy: &TuyChonTach) -> Result<KetQuaTach, String> {
    // Quét nền đọc chữ nhường lõi cho Tách tới khi lệnh này xong (kể cả lỗi / panic)
    struct NhuongQuetNen;
    impl Drop for NhuongQuetNen {
        fn drop(&mut self) {
            crate::chung::pdf::lop_chu_ocr::SO_TACH_DANG_CHAY.fetch_sub(1, Ordering::Relaxed);
        }
    }
    crate::chung::pdf::lop_chu_ocr::SO_TACH_DANG_CHAY.fetch_add(1, Ordering::Relaxed);
    let _nhuong = NhuongQuetNen;
    if let Some(e) = tuy.cat.loi() {
        return Err(format!("Cắt nâng cao còn chip lỗi: {e}"));
    }
    kiem_mau_ten(mau)?;
    crate::chung::nhat_ky_sap::dang_lam(Some(&format!("Tách {} hồ sơ từ {}", ho_so.len(), nguon.display())));
    let tung: Vec<(usize, Result<KetQuaHoSo, String>)> = pool_tach().install(|| ho_so
        .par_iter()
        .enumerate()
        .filter(|_| !dung.load(Ordering::Relaxed))
        .map(|(i, hs)| {
            // Một hồ sơ gây panic (lỗi trong thư viện PDF) chỉ thành lỗi của hồ sơ đó, không làm hỏng cả lô
            let thu_muc_hs = dau_ra::thu_muc_van_ban(nguon, ra, &hs.pdf, tuy.dau_ra.ghi_ra);
            // Nhãn lấy theo nội dung file lúc mở: file bị thay bản khác (kể cả giữ thời điểm sửa) → không tách hồ sơ này
            if let Some((ma, n)) = hs.id {
                let that = std::fs::metadata(&hs.pdf).ok().and_then(|m| Some((crate::chung::pdf::cache_trang::van_tay_file(&hs.pdf, m.len()).ok()?, m.len())));
                if that != Some((ma, n)) {
                    bao(SuKienTach::XongHoSo { ho_so: i, so_trang: 0, dung_luong: 0, loi: true });
                    return (i, Err("file đã thay đổi so với lúc phân tích — mở lại thư mục / Phân tích lại rồi tách".to_string()));
                }
            }
            // Trần RAM chung của Tách: hồ sơ xin phần ước tính theo dung lượng file trước khi dựng PDF đích + nén ảnh,
            // đợi khi các hồ sơ đang chạy đã dùng hết ngân sách (hồ sơ lớn hơn cả ngân sách vẫn chạy một mình)
            let _phan = gioi_han_tach().xin(byte_uoc_tinh(&hs.pdf));
            let kq = crate::chung::chan_panic::chay("tách", || tach_ho_so(hs, tuy.xoa_ghim_cua(i), &thu_muc_hs, mau, tuy, i, bao)).map_err(ro_loi);
            let (so_trang, dung_luong) = kq.as_ref().map_or((0, 0), |k| k.0.iter().fold((0, 0), |(t, d), x| (t + x.so_trang, d + x.dung_luong)));
            bao(SuKienTach::XongHoSo { ho_so: i, so_trang, dung_luong, loi: kq.is_err() });
            (i, kq)
        })
        .collect());
    crate::chung::nhat_ky_sap::dang_lam(None);
    let mut kq = KetQuaTach::default();
    let mut tung = tung;
    tung.sort_by_key(|x| x.0);
    // Văn bản của từng hồ sơ tách xong: nhớ lại (bộ quét bỏ qua) và dọn văn bản cũ không còn sinh ra
    let xong: Vec<(PathBuf, Vec<PathBuf>)> = tung.iter().filter_map(|(i, r)| r.as_ref().ok().map(|k| (ho_so[*i].pdf.clone(), k.0.iter().map(|d| d.file_ra.clone()).collect()))).collect();
    let goc_lo: Vec<PathBuf> = ho_so.iter().map(|h| h.pdf.clone()).collect();
    match super::van_ban_da_tach::cap_nhat(nguon, &goc_lo, &xong) {
        Ok(cu) => kq.khong_xoa.extend(cu),
        Err(e) => kq.canh_bao.push(e),
    }
    for (i, r) in tung {
        match r {
            Ok((dong, nguyen, cb, khong_xoa)) => {
                kq.dong.extend(dong);
                kq.sao_nguyen += nguyen as usize;
                kq.canh_bao.extend(cb);
                kq.khong_xoa.extend(khong_xoa);
            }
            Err(e) => kq.loi.push((ho_so[i].pdf.clone(), e)),
        }
    }
    Ok(kq)
}

/// Đường dẫn tuyệt đối chuẩn của `p`: chuẩn hoá phần đầu có thật trên đĩa rồi nối phần còn lại. Windows (NTFS không
/// quy đổi NFC/NFD): đường dẫn dựng từ khoá NFC tới thư mục tên NFD "không tồn tại" — vẫn phải cùng dạng (`\\?\C:\…`)
/// với đường dẫn thật để so sau khi NFC.
fn chuan_hoa_mot_phan(p: &Path) -> PathBuf {
    let mut con = Vec::new();
    let mut dau = p;
    loop {
        if let Ok(c) = std::fs::canonicalize(dau) {
            return con.iter().rev().fold(c, |d, t| d.join(t));
        }
        match (dau.parent(), dau.file_name()) {
            (Some(cha), Some(ten)) => {
                con.push(ten.to_os_string());
                dau = cha;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// Ghép hồ sơ tìm thấy trong `thu_muc` với nhãn + góc xoay đọc từ file.
/// `goc_nhan` = thư mục gốc để hiểu đường dẫn tương đối trong file nhãn; file xoay luôn tương đối với `thu_muc`.
/// Trả hồ sơ + cảnh báo (dòng nhãn trỏ tới file không có trong thư mục).
pub fn ghep_ho_so(pdf: &[PathBuf], nhan: super::nhan::BangNhan, goc_nhan: &Path, xoay: super::nhan::BangXoay, thu_muc: &Path) -> (Vec<HoSoTach>, Vec<String>) {
    use super::nhan::duong_dan_that;
    // Khớp theo đường dẫn tuyệt đối dạng NFC: khoá trong file nhãn đã NFC, tên trên đĩa (Drive trên Mac) có thể NFD
    let chuan = |p: &Path| crate::chung::duong_dan::nfc(&chuan_hoa_mot_phan(p).to_string_lossy());
    let mut theo_file: std::collections::HashMap<String, HoSoTach> = pdf.iter().map(|p| (chuan(p), HoSoTach { pdf: p.clone(), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None })).collect();
    let mut canh_bao = Vec::new();
    for (p, n) in nhan {
        match theo_file.get_mut(&chuan(&duong_dan_that(goc_nhan, &p))) {
            Some(hs) => hs.nhan = n,
            None => canh_bao.push(format!("file nhãn có {p} nhưng không thấy trong thư mục — bỏ qua")),
        }
    }
    for (p, x) in xoay {
        match theo_file.get_mut(&chuan(&duong_dan_that(thu_muc, &p))) {
            Some(hs) => hs.xoay = x,
            None => canh_bao.push(format!("file xoay có {p} nhưng không thấy trong thư mục — bỏ qua")),
        }
    }
    let mut ho_so: Vec<HoSoTach> = theo_file.into_values().collect();
    ho_so.sort_by(|a, b| a.pdf.cmp(&b.pdf));
    (ho_so, canh_bao)
}

/// Gắn thứ tự trang đọc từ `thu_tu_trang.txt` vào hồ sơ (khớp đường dẫn như file nhãn: tương đối từ `goc`).
/// Trả cảnh báo cho dòng trỏ tới file không có trong danh sách.
pub fn gan_thu_tu(ho_so: &mut [HoSoTach], bang: super::thu_tu::BangThuTu, goc: &Path) -> Vec<String> {
    use super::nhan::duong_dan_that;
    let chuan = |p: &Path| crate::chung::duong_dan::nfc(&chuan_hoa_mot_phan(p).to_string_lossy());
    let mut canh_bao = Vec::new();
    for (p, ds) in bang {
        let khoa = chuan(&duong_dan_that(goc, &p));
        match ho_so.iter_mut().find(|h| chuan(&h.pdf) == khoa) {
            Some(h) => h.thu_tu = ds,
            None => canh_bao.push(format!("file thứ tự trang có {p} nhưng không thấy trong thư mục — bỏ qua")),
        }
    }
    canh_bao
}

/// Cột "Dải trang" của log: dải trang gốc liền nhau tăng dần ghi `tu-den` như cũ; hồ sơ đã đổi thứ tự (dải không còn
/// liền nhau) ghi danh sách trang gốc theo thứ tự ghép, dạng gọn `5-6, 3-4, 7`.
fn dai_trang_log(d: &DongLog) -> String {
    let lien = d.trang_dai.windows(2).all(|w| w[1] == w[0] + 1);
    match (lien, d.trang_dai.first(), d.trang_dai.last()) {
        (true, Some(tu), Some(den)) => format!("{tu}-{den}"),
        (false, ..) => super::thu_tu::rut_gon(&d.trang_dai, ", "),
        _ => format!("{}-{}", d.tu, d.den),
    }
}

/// Nội dung `ketqua_tach.txt` (UTF-8, tab, có tiêu đề, STT liên tục; đường dẫn file ra tuyệt đối; trang 1-based).
pub fn noi_dung_log(dong: &[DongLog]) -> String {
    let mut s = format!("{TIEU_DE_LOG}\n");
    for (i, d) in dong.iter().enumerate() {
        let bo = d.trang_bo.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ");
        s.push_str(&format!("{}\t{}\t{}\t{}\t[{bo}]\t{}\n", i + 1, d.file_vao.display(), dai_trang_log(d), d.file_ra.display(), d.so_trang));
    }
    s
}

/// Dòng ghi thêm cuối log (bắt đầu bằng `#` để script đọc bảng bỏ qua): part cũ không xoá được.
pub fn dong_log_khong_xoa(khong_xoa: &[PathBuf]) -> String {
    khong_xoa.iter().map(|p| format!("# Không xoá được file cũ (có thể đang mở): {}\n", p.display())).collect()
}

/// Dòng `#` cuối log: hồ sơ lỗi (không tách được) và cảnh báo (dải toàn trắng, hồ sơ 0 trang) — để xem lại đủ sau popup.
pub fn dong_log_loi(loi: &[(PathBuf, String)], canh_bao: &[String]) -> String {
    let mut s: String = loi.iter().map(|(p, e)| format!("# Lỗi {}: {e}\n", p.display())).collect();
    s.extend(canh_bao.iter().map(|c| format!("# Cảnh báo {c}\n")));
    s
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::chung::duong_dan::nam_trong;

    #[test]
    fn thu_muc_ra_theo_hau_to_chan_ra_trong_nguon_ca_khac_hoa_thuong_va_nfd() {
        let nguon = Path::new("/a/Hồ sơ");
        assert_eq!(thu_muc_ra_hau_to(nguon, None, "_xoaghim").unwrap(), Path::new("/a/Hồ sơ_xoaghim"));
        assert_eq!(thu_muc_ra(nguon, None).unwrap(), Path::new("/a/Hồ sơ_vanban"));
        assert_eq!(thu_muc_ra_hau_to(nguon, Some(Path::new("/b")), "_xoaghim").unwrap(), Path::new("/b/Hồ sơ_xoaghim"));
        // Thư mục cha chọn nằm trong nguồn, viết khác hoa / thường và dạng NFD (macOS)
        let nfd: String = unicode_normalization::UnicodeNormalization::nfd("/A/hỒ SƠ/con").collect();
        assert!(thu_muc_ra_hau_to(nguon, Some(Path::new(&nfd)), "_xoaghim").is_err());
        assert!(!nam_trong(Path::new("/a/Hồ sơ_xoaghim"), nguon), "cùng tiền tố chữ nhưng là thư mục khác");
    }

    #[test]
    fn file_bi_thay_ban_khac_giu_thoi_diem_sua_khong_tach_theo_nhan_cu() {
        let d = std::env::temp_dir().join(format!("dema4_tach_thay_file_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("a.pdf");
        tao_pdf(&pdf, 3);
        let md = std::fs::metadata(&pdf).unwrap();
        let id = (crate::chung::pdf::cache_trang::van_tay_file(&pdf, md.len()).unwrap(), md.len());
        // Thay bằng bản khác cùng kích thước, giữ thời điểm sửa
        let mut b = std::fs::read(&pdf).unwrap();
        let n = b.len();
        b[n - 3] ^= 1;
        std::fs::write(&pdf, &b).unwrap();
        std::fs::File::options().write(true).open(&pdf).unwrap().set_modified(md.modified().unwrap()).unwrap();
        let hs = vec![HoSoTach { pdf: pdf.clone(), nhan: [(2, Nhan::Index)].into_iter().collect(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: Some(id) }];
        let kq = tach_thu_muc(&nguon, &d.join("ra"), &hs, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert!(kq.dong.is_empty() && kq.loi.len() == 1 && kq.loi[0].1.contains("đã thay đổi"), "{:?}", kq.loi);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghep_ho_so_khop_ten_file_nfd_tren_dia_voi_khoa_nfc() {
        let d = std::env::temp_dir().join(format!("dema4_ghep_nfd_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nfd = "Ha\u{0309}i Du\u{031b}o\u{031b}ng";
        std::fs::create_dir_all(d.join(nfd)).unwrap();
        let pdf = d.join(nfd).join("a.pdf");
        tao_pdf(&pdf, 2);
        let khoa = super::super::nhan::duong_dan_ghi(&d, &pdf); // NFC
        let mut nhan = super::super::nhan::BangNhan::new();
        nhan.entry(khoa).or_default().insert(2, super::super::nhan::Nhan::Index);
        let (ho_so, canh_bao) = ghep_ho_so(std::slice::from_ref(&pdf), nhan, &d, Default::default(), &d);
        assert!(canh_bao.is_empty(), "{canh_bao:?}");
        assert_eq!(ho_so.len(), 1);
        assert_eq!(ho_so[0].nhan.len(), 1, "nhãn khoá NFC gắn đúng file tên NFD trên đĩa");
        let _ = std::fs::remove_dir_all(&d);
    }
    use mupdf::pdf::PdfDocument;

    use crate::chung::thu_nghiem::tao_pdf;

    /// PDF mật khẩu người dùng: báo lỗi, không ghi file (ghi ra sẽ là PDF hỏng); chỉ mật khẩu chủ sở hữu: tách bình thường.
    #[test]
    fn pdf_mat_khau_bao_loi_khong_ghi_file_hong() {
        use mupdf::pdf::{Encryption, PdfWriteOptions};
        let goc = std::env::temp_dir().join(format!("dema4_mat_khau_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&goc.join("goc.pdf"), 4);
        let doc = PdfDocument::open(goc.join("goc.pdf").to_str().unwrap()).unwrap();
        for (ten, nguoi_dung) in [("mk_user.pdf", "matkhau"), ("mk_owner.pdf", "")] {
            let mut tc = PdfWriteOptions::default();
            tc.set_encryption(Encryption::Aes128).set_user_password(nguoi_dung).set_owner_password("chu");
            doc.save_with_options(nguon.join(ten).to_str().unwrap(), tc).unwrap();
        }
        let nhan: BTreeMap<usize, Nhan> = [(2, Nhan::Index)].into();
        let ho_so = vec![
            HoSoTach { pdf: nguon.join("mk_user.pdf"), nhan: nhan.clone(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
            HoSoTach { pdf: nguon.join("mk_owner.pdf"), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
        ];
        let ra = thu_muc_ra(&nguon, None).unwrap();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(kq.loi.len(), 1, "{:?}", kq.loi);
        assert!(kq.loi[0].0.ends_with("mk_user.pdf") && kq.loi[0].1.contains("mật khẩu"), "{:?}", kq.loi);
        assert!(!ra.join("mk_user").exists(), "không được ghi file nào từ PDF có mật khẩu");
        assert_eq!(chu_cac_trang(&ra.join("mk_owner").join("mk_owner.1.pdf")), ["Trang 1"]);
        assert_eq!(chu_cac_trang(&ra.join("mk_owner").join("mk_owner.2.pdf")), ["Trang 3", "Trang 4"]);
        // Lúc phân tích cũng chặn: hồ sơ báo lỗi, không hiện trang để gán nhãn
        assert!(crate::chung::phan_tich::dung_luong::doc_thong_tin_file(&nguon.join("mk_user.pdf")).unwrap_err().contains("mật khẩu"));
        assert_eq!(crate::chung::phan_tich::dung_luong::doc_thong_tin_file(&nguon.join("mk_owner.pdf")).unwrap().len(), 4);
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Hồ sơ hỏng chỉ lỗi riêng nó; hồ sơ 0 trang thành cảnh báo; văn bản ghi qua file tạm, không để sót `.tmp`
    /// (kể cả file tạm bỏ dở của lần trước); lỗi + cảnh báo có dòng `#` trong log.
    #[test]
    fn ho_so_loi_khong_chan_ho_so_khac_khong_sot_file_tam_va_ghi_log() {
        let goc = std::env::temp_dir().join(format!("dema4_hs_loi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&nguon.join("ok.pdf"), 3);
        tao_pdf(&nguon.join("trong.pdf"), 0);
        std::fs::write(nguon.join("hong.pdf"), b"%PDF-1.4\nrac rac rac").unwrap();
        let ra = thu_muc_ra(&nguon, None).unwrap();
        std::fs::create_dir_all(ra.join("ok")).unwrap();
        std::fs::write(ra.join("ok").join("ok.9.pdf.tmp"), b"do dang").unwrap();
        let nhan: BTreeMap<usize, Nhan> = [(2, Nhan::Index)].into();
        let ho_so: Vec<HoSoTach> = ["ok.pdf", "trong.pdf", "hong.pdf"].iter().map(|t| HoSoTach { pdf: nguon.join(t), nhan: nhan.clone(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }).collect();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(kq.loi.len(), 1, "{:?}", kq.loi);
        assert!(kq.loi[0].0.ends_with("hong.pdf") && kq.loi[0].1.contains("file hỏng hoặc không phải PDF"), "{:?}", kq.loi);
        assert!(kq.canh_bao.iter().any(|c| c.contains("trong.pdf") && c.contains("0 trang")), "{:?}", kq.canh_bao);
        let mut ten: Vec<String> = std::fs::read_dir(ra.join("ok")).unwrap().map(|m| m.unwrap().file_name().to_string_lossy().into_owned()).collect();
        ten.sort();
        assert_eq!(ten, ["ok.1.pdf", "ok.2.pdf"], "không còn file tạm");
        let log = dong_log_loi(&kq.loi, &kq.canh_bao);
        assert!(log.contains("# Lỗi ") && log.contains("hong.pdf") && log.contains("# Cảnh báo ") && log.contains("0 trang"), "{log}");
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Luồng tách báo đủ sự kiện: mỗi văn bản 1 cặp bắt đầu / xong, mỗi hồ sơ 1 sự kiện xong với tổng trang + dung lượng.
    #[test]
    fn bao_tien_do_tung_van_ban_va_ho_so() {
        use std::sync::Mutex;
        let goc = std::env::temp_dir().join(format!("dema4_tien_do_tach_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&nguon.join("a.pdf"), 5);
        tao_pdf(&nguon.join("b.pdf"), 2);
        let nhan: BTreeMap<usize, Nhan> = [(2, Nhan::Index), (4, Nhan::Split)].into();
        let ho_so = vec![HoSoTach { pdf: nguon.join("a.pdf"), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }, HoSoTach { pdf: nguon.join("b.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }];
        let ra = thu_muc_ra(&nguon, None).unwrap();
        let sk: Mutex<Vec<SuKienTach>> = Mutex::new(Vec::new());
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|s| sk.lock().unwrap().push(s)).unwrap();
        let sk = sk.into_inner().unwrap();
        let dem = |f: &dyn Fn(&SuKienTach) -> bool| sk.iter().filter(|s| f(s)).count();
        assert_eq!(kq.dong.len(), 4, "a: 1 | 3 | 4-5; b: nguyên");
        assert_eq!(dem(&|s| matches!(s, SuKienTach::BatDauVanBan { .. })), 4);
        assert_eq!(dem(&|s| matches!(s, SuKienTach::XongVanBan { .. })), 4);
        // Tiến độ theo trang: tổng các lần báo = tổng trang ghi ra (thanh tiến độ tới đúng 100 %)
        let tong = |f: &dyn Fn(&SuKienTach) -> usize| sk.iter().map(f).sum::<usize>();
        let trang_bao = tong(&|s| if let SuKienTach::XongTrang { so, .. } = s { *so } else { 0 });
        assert_eq!(trang_bao, tong(&|s| if let SuKienTach::XongVanBan { so_trang, .. } = s { *so_trang } else { 0 }));
        assert_eq!(trang_bao, 6);
        let xong_hs: Vec<_> = sk.iter().filter_map(|s| if let SuKienTach::XongHoSo { ho_so, so_trang, dung_luong, loi } = s { Some((*ho_so, *so_trang, *dung_luong, *loi)) } else { None }).collect();
        assert_eq!(xong_hs.len(), 2);
        assert!(xong_hs.iter().any(|&(h, t, d, l)| h == 0 && t == 4 && d > 0 && !l), "{xong_hs:?}");
        assert!(xong_hs.iter().any(|&(h, t, d, l)| h == 1 && t == 2 && d > 0 && !l), "{xong_hs:?}");
        assert!(kq.dong.iter().all(|d| d.dung_luong > 0));
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Chữ trên từng trang của PDF (để biết trang nào nằm trong văn bản).
    fn chu_cac_trang(p: &Path) -> Vec<String> {
        let doc = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        (0..doc.page_count().unwrap()).map(|i| doc.load_page(i).unwrap().text(Default::default()).unwrap().trim().to_string()).collect()
    }

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_tach_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ten_va_thu_muc_ra() {
        assert_eq!(ten_van_ban(MAU_TEN_MAC_DINH, "L1_05_13", 3), "L1_05_13.3.pdf");
        assert_eq!(ten_van_ban("{hoso}_{n3}", "L1_05_13", 1), "L1_05_13_001.pdf");
        assert_eq!(ten_van_ban("{hoso}.{n7}", "L1_05_13", 12), "L1_05_13.0000012.pdf", "đệm 7 chữ số như TEXT(n, \"0000000\")");
        assert!(kiem_mau_ten("{hoso}.{n7}").is_ok() && kiem_mau_ten("{hoso}").is_err());
        assert!(khop_mau("{hoso}.{n7}", "L1_05_13", "L1_05_13.0000012.pdf") && !khop_mau("{hoso}.{n7}", "L1_05_13", "L1_05_13.12.pdf"));
        assert_eq!(ten_van_ban("{hoso}:{n}", "Hồ sơ số 5", 2), "Hồ sơ số 5_2.pdf");
        assert!(kiem_mau_ten("{hoso}_part").is_err());
        let nguon = Path::new("/du_lieu/mau2");
        assert_eq!(thu_muc_ra(nguon, None).unwrap(), PathBuf::from("/du_lieu/mau2_vanban"));
        assert_eq!(thu_muc_ra(nguon, Some(Path::new("/ra"))).unwrap(), PathBuf::from("/ra/mau2_vanban"));
        assert!(thu_muc_ra(nguon, Some(Path::new("/du_lieu/mau2/con"))).is_err());
        assert!(khop_mau(MAU_TEN_MAC_DINH, "a_b", "a_b.12.pdf"));
        assert!(!khop_mau(MAU_TEN_MAC_DINH, "a_b", "a_b.x.pdf"));
        assert!(!khop_mau(MAU_TEN_MAC_DINH, "a_b", "ghi_chu.pdf"));
        assert!(khop_mau("{hoso}_{n3}", "a", "a_004.pdf"));
    }

    #[test]
    fn tach_dung_trang_giu_cau_truc_va_chay_lai_khong_lan() {
        let goc = thu_muc_tam("cau_truc");
        let nguon = goc.join("mau2");
        let con = nguon.join("HOP 462").join("4766");
        std::fs::create_dir_all(&con).unwrap();
        std::fs::create_dir_all(nguon.join("chi_co_anh")).unwrap();
        std::fs::write(nguon.join("chi_co_anh").join("a.jpg"), b"x").unwrap();
        tao_pdf(&con.join("4766.pdf"), 10);
        tao_pdf(&nguon.join("goc.pdf"), 3);
        let nhan: BTreeMap<usize, Nhan> = [(3, Nhan::Index), (5, Nhan::Trang), (7, Nhan::Split)].into_iter().collect();
        let xoay: BTreeMap<usize, Xoay> = [(9, Xoay { goc: 90, xac_nhan: false })].into_iter().collect();
        let ho_so = vec![
            HoSoTach { pdf: con.join("4766.pdf"), nhan: nhan.clone(), xoay: xoay.clone(), thu_tu: Vec::new(), id: None },
            HoSoTach { pdf: nguon.join("goc.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
        ];
        let ra = thu_muc_ra(&nguon, None).unwrap();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        let thu_muc_hs = ra.join("HOP 462").join("4766").join("4766");
        assert_eq!(chu_cac_trang(&thu_muc_hs.join("4766.1.pdf")), vec!["Trang 1", "Trang 2"]);
        assert_eq!(chu_cac_trang(&thu_muc_hs.join("4766.2.pdf")), vec!["Trang 4", "Trang 6"]);
        assert_eq!(chu_cac_trang(&thu_muc_hs.join("4766.3.pdf")), vec!["Trang 7", "Trang 8", "Trang 9", "Trang 10"]);
        // Trang 9 xoay 90 → trang thứ 3 của part3 mang /Rotate 90; file gốc không đổi
        let doc = PdfDocument::open(thu_muc_hs.join("4766.3.pdf").to_str().unwrap()).unwrap();
        assert_eq!(doc.find_page(2).unwrap().get_dict("Rotate").unwrap().unwrap().as_int().unwrap(), 90);
        drop(doc); // Windows không xoá được file đang mở (lần chạy lại bên dưới phải xoá part3)
        // Hồ sơ không nhãn → chép nguyên từng byte; thư mục chỉ có ảnh không được tạo
        assert_eq!(std::fs::read(ra.join("goc").join("goc.1.pdf")).unwrap(), std::fs::read(nguon.join("goc.pdf")).unwrap());
        assert_eq!(kq.sao_nguyen, 1);
        assert!(!ra.join("chi_co_anh").exists());
        // Log 1-based, STT liên tục
        let log = noi_dung_log(&kq.dong);
        let dong: Vec<&str> = log.lines().collect();
        assert_eq!(dong[0], TIEU_DE_LOG);
        assert!(dong[2].starts_with("2\t") && dong[2].contains("\t4-6\t") && dong[2].ends_with("\t[5]\t2"), "{}", dong[2]);
        assert_eq!(dong.len(), 1 + 4);
        // Chạy lại với ít văn bản hơn → part thừa cũ bị xoá, file khác trong thư mục giữ nguyên
        std::fs::write(thu_muc_hs.join("ghi_chu.txt"), b"giu").unwrap();
        let ho_so_2 = vec![HoSoTach { pdf: con.join("4766.pdf"), nhan: [(3, Nhan::Index)].into_iter().collect(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }];
        let kq2 = tach_thu_muc(&nguon, &ra, &ho_so_2, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(kq2.dong.len(), 2);
        assert!(!thu_muc_hs.join("4766.3.pdf").exists());
        assert!(thu_muc_hs.join("ghi_chu.txt").exists());
        assert!(kq2.khong_xoa.is_empty());
        // Part cũ không xoá được (Windows: file đang mở; giả lập bằng thư mục trùng tên part) → báo lại, không im lặng
        std::fs::create_dir(thu_muc_hs.join("4766.3.pdf")).unwrap();
        std::fs::write(thu_muc_hs.join("4766.3.pdf").join("x"), b"").unwrap();
        let kq3 = tach_thu_muc(&nguon, &ra, &ho_so_2, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert!(kq3.loi.is_empty(), "{:?}", kq3.loi);
        assert_eq!(kq3.khong_xoa, vec![thu_muc_hs.join("4766.3.pdf")]);
        assert!(dong_log_khong_xoa(&kq3.khong_xoa).starts_with("# Không xoá được file cũ"));
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn tach_theo_thu_tu_trang_da_doi_ghep_dung_trang_va_ghi_log_gon() {
        let goc = thu_muc_tam("thu_tu");
        let nguon = goc.join("mau");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&nguon.join("a.pdf"), 6);
        tao_pdf(&nguon.join("b.pdf"), 3);
        tao_pdf(&nguon.join("c.pdf"), 3);
        let nhan: BTreeMap<usize, Nhan> = [(3, Nhan::Index)].into_iter().collect();
        let ho_so = vec![
            // Tờ Index (gốc 3) dời xuống giữa: [4,5] | [1,2,6]
            HoSoTach { pdf: nguon.join("a.pdf"), nhan, xoay: BTreeMap::new(), thu_tu: vec![4, 5, 3, 1, 2, 6], id: None },
            // Không nhãn nhưng đã đổi thứ tự: phải ghi lại file, không chép nguyên
            HoSoTach { pdf: nguon.join("b.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: vec![3, 2, 1], id: None },
            // Thứ tự lưu không khớp số trang của file: bỏ, tách theo thứ tự gốc + cảnh báo
            HoSoTach { pdf: nguon.join("c.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: vec![2, 1], id: None },
        ];
        let ra = thu_muc_ra(&nguon, None).unwrap();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(chu_cac_trang(&ra.join("a").join("a.1.pdf")), vec!["Trang 4", "Trang 5"]);
        assert_eq!(chu_cac_trang(&ra.join("a").join("a.2.pdf")), vec!["Trang 1", "Trang 2", "Trang 6"]);
        assert_eq!(chu_cac_trang(&ra.join("b").join("b.1.pdf")), vec!["Trang 3", "Trang 2", "Trang 1"]);
        assert_eq!(chu_cac_trang(&ra.join("c").join("c.1.pdf")), vec!["Trang 1", "Trang 2", "Trang 3"]);
        assert_eq!(kq.sao_nguyen, 1, "chỉ c (thứ tự bỏ) được chép nguyên");
        assert_eq!(kq.canh_bao.len(), 1);
        assert!(kq.canh_bao[0].contains("thứ tự trang") && kq.canh_bao[0].contains("c.pdf"), "{:?}", kq.canh_bao);
        let log = noi_dung_log(&kq.dong);
        let dong: Vec<&str> = log.lines().collect();
        // a part 1: gốc 4–5 (liền nhau → như cũ); part 2: gốc 1, 2, 6 → gọn "1-2, 6"
        assert!(dong[1].contains("\t4-5\t") && dong[1].ends_with("\t[]\t2"), "{}", dong[1]);
        assert!(dong[2].contains("\t1-2, 6\t") && dong[2].ends_with("\t[]\t3"), "{}", dong[2]);
        assert!(dong[3].contains("\t3, 2, 1\t"), "{}", dong[3]);
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn cat_nang_cao_xuat_dung_trang() {
        let goc = thu_muc_tam("cat_nc");
        let nguon = goc.join("mau");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&nguon.join("a.pdf"), 12);
        tao_pdf(&nguon.join("b.pdf"), 3);
        // a: Index 1, trắng 4, Split 7, trắng 10 → văn bản [2,3,5,6] và [7,8,9,11,12]; b: không nhãn, 1 văn bản
        let nhan: BTreeMap<usize, Nhan> = [(1, Nhan::Index), (4, Nhan::Trang), (7, Nhan::Split), (10, Nhan::Trang)].into_iter().collect();
        let ho_so = vec![
            HoSoTach { pdf: nguon.join("a.pdf"), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
            HoSoTach { pdf: nguon.join("b.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
        ];
        let ra = thu_muc_ra(&nguon, None).unwrap();
        let tuy = TuyChonTach { cat: CatNangCao::moi(vec!["đầu".into(), "3-4".into(), "cuối".into()]), ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(chu_cac_trang(&ra.join("a").join("a.1.pdf")), vec!["Trang 2", "Trang 5", "Trang 6"]);
        assert_eq!(chu_cac_trang(&ra.join("a").join("a.2.pdf")), vec!["Trang 7", "Trang 9", "Trang 11", "Trang 12"]);
        assert_eq!(chu_cac_trang(&ra.join("b").join("b.1.pdf")), vec!["Trang 1", "Trang 3"], "không nhãn nhưng có chip: không chép nguyên");
        assert_eq!(kq.sao_nguyen, 0);
        // Log: trang bỏ gồm trang trắng và trang không lấy, theo vị trí; dải trang chỉ liệt kê trang đã lấy
        let log = noi_dung_log(&kq.dong);
        let dong: Vec<&str> = log.lines().collect();
        assert!(dong[1].contains("\t2, 5-6\t") && dong[1].ends_with("\t[3, 4]\t3"), "{}", dong[1]);
        assert!(dong[2].contains("\t7, 9, 11-12\t") && dong[2].ends_with("\t[8, 10]\t4"), "{}", dong[2]);
        // Chip lấy hết 1 văn bản không còn trang (a part 1 chỉ có 4 trang, chip 5 vượt) → không file, có cảnh báo
        let tuy2 = TuyChonTach { cat: CatNangCao::moi(vec!["5".into()]), ..Default::default() };
        let ra2 = goc.join("ra2");
        let kq2 = tach_thu_muc_voi(&nguon, &ra2, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy2).unwrap();
        assert!(!ra2.join("a").join("a.2.pdf").exists());
        assert_eq!(chu_cac_trang(&ra2.join("a").join("a.1.pdf")), vec!["Trang 12"], "văn bản 5 trang lấy trang thứ 5; văn bản 4 trang bị bỏ nên văn bản kia thành part 1");
        assert!(!ra2.join("b").join("b.1.pdf").exists());
        assert_eq!(kq2.canh_bao.len(), 2, "{:?}", kq2.canh_bao);
        assert!(kq2.canh_bao.iter().all(|c| c.contains("không có trang theo chip")));
        // Chip lỗi → từ chối tách
        let tuy3 = TuyChonTach { cat: CatNangCao::moi(vec!["5-3".into()]), ..Default::default() };
        assert!(tach_thu_muc_voi(&nguon, &goc.join("ra3"), &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy3).is_err());
        assert!(!goc.join("ra3").exists());
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn khong_chip_cho_ket_qua_giong_duong_cu() {
        let goc = thu_muc_tam("khong_chip");
        let nguon = goc.join("mau");
        std::fs::create_dir_all(&nguon).unwrap();
        tao_pdf(&nguon.join("a.pdf"), 8);
        tao_pdf(&nguon.join("b.pdf"), 3);
        let nhan: BTreeMap<usize, Nhan> = [(1, Nhan::Index), (4, Nhan::Trang), (6, Nhan::Split)].into_iter().collect();
        let ho_so = vec![
            HoSoTach { pdf: nguon.join("a.pdf"), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
            HoSoTach { pdf: nguon.join("b.pdf"), nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
        ];
        let (ra_cu, ra_moi) = (goc.join("cu"), goc.join("moi"));
        let kq_cu = tach_thu_muc(&nguon, &ra_cu, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        let kq_moi = tach_thu_muc_voi(&nguon, &ra_moi, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &TuyChonTach::default()).unwrap();
        assert_eq!((kq_cu.dong.len(), kq_cu.sao_nguyen), (kq_moi.dong.len(), kq_moi.sao_nguyen));
        for (c, m) in kq_cu.dong.iter().zip(&kq_moi.dong) {
            assert_eq!((c.tu, c.den, &c.trang_dai, &c.trang_bo, c.so_trang), (m.tu, m.den, &m.trang_dai, &m.trang_bo, m.so_trang));
            assert_eq!(std::fs::read(&c.file_ra).unwrap(), std::fs::read(&m.file_ra).unwrap());
        }
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn log_dai_trang_giu_dinh_dang_cu_khi_khong_doi_thu_tu() {
        let dong = |trang_dai: Vec<usize>, tu: usize, den: usize, bo: Vec<usize>| DongLog { file_vao: "a.pdf".into(), tu, den, trang_dai, file_ra: "ra/a.1.pdf".into(), trang_bo: bo, so_trang: 3, dung_luong: 0 };
        let log = noi_dung_log(&[dong(vec![4, 5, 6], 4, 6, vec![5]), dong(vec![7], 7, 7, vec![]), dong(vec![5, 6, 3, 4, 7], 1, 5, vec![])]);
        let d: Vec<&str> = log.lines().collect();
        assert_eq!(d[1], "1\ta.pdf\t4-6\tra/a.1.pdf\t[5]\t3");
        assert_eq!(d[2], "2\ta.pdf\t7-7\tra/a.1.pdf\t[]\t3", "1 trang vẫn ghi tu-den như cũ");
        assert_eq!(d[3], "3\ta.pdf\t5-6, 3-4, 7\tra/a.1.pdf\t[]\t3");
    }

    #[test]
    fn gan_thu_tu_vao_ho_so_theo_duong_dan_file() {
        let goc = thu_muc_tam("gan_thu_tu");
        let (a, b) = (goc.join("a.pdf"), goc.join("x").join("b.pdf"));
        std::fs::create_dir_all(goc.join("x")).unwrap();
        let mut ho_so = vec![
            HoSoTach { pdf: a, nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
            HoSoTach { pdf: b, nhan: BTreeMap::new(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None },
        ];
        let (bang, cb) = super::super::thu_tu::doc_file_thu_tu("x/b.pdf;3,1-2\nkhong_co.pdf;2,1\n", &|_| None);
        assert!(cb.is_empty());
        let canh_bao = gan_thu_tu(&mut ho_so, bang, &goc);
        assert_eq!(ho_so[1].thu_tu, vec![3, 1, 2]);
        assert!(ho_so[0].thu_tu.is_empty());
        assert_eq!(canh_bao.len(), 1);
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn hai_ho_so_trung_ten_khac_thu_muc_khong_de_nhau() {
        let goc = thu_muc_tam("trung_ten");
        let nguon = goc.join("nguon");
        for d in ["a", "b"] {
            std::fs::create_dir_all(nguon.join(d)).unwrap();
        }
        tao_pdf(&nguon.join("a").join("x.pdf"), 2);
        tao_pdf(&nguon.join("b").join("x.pdf"), 3);
        let ho_so: Vec<HoSoTach> = ["a", "b"].iter().map(|d| HoSoTach { pdf: nguon.join(d).join("x.pdf"), nhan: [(1, Nhan::Trang)].into_iter().collect(), xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }).collect();
        let ra = thu_muc_ra(&nguon, None).unwrap();
        tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(chu_cac_trang(&ra.join("a/x/x.1.pdf")), vec!["Trang 2"]);
        assert_eq!(chu_cac_trang(&ra.join("b/x/x.1.pdf")), vec!["Trang 2", "Trang 3"]);
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Mẫu 1: cắt theo nhãn b3 → 211 part, mỗi part trùng số trang + ảnh từng trang với `pdf_vanban` của b3.
    #[test]
    #[ignore = "cần DEMA4_MAU_TACH (thư mục mẫu 1)"]
    fn tach_mau_1_khop_211_part_b3() {
        use crate::chung::pdf::cat::hash_anh_trang;
        use super::super::nhan::{doc_file_nhan, duong_dan_that};
        let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("đặt DEMA4_MAU_TACH");
        let (bang, _) = doc_file_nhan(&std::fs::read_to_string(mau.join("index_and_blank.txt")).unwrap(), &|_| None).unwrap();
        let ho_so: Vec<HoSoTach> = bang.into_iter().map(|(p, nhan)| HoSoTach { pdf: duong_dan_that(&mau, &p), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }).collect();
        let nguon = mau.join("pdf_goc");
        let ra = std::env::temp_dir().join("dema4_tach_mau1");
        let _ = std::fs::remove_dir_all(&ra);
        let t0 = std::time::Instant::now();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        println!("{} part, {:.1} s", kq.dong.len(), t0.elapsed().as_secs_f64());
        assert!(kq.loi.is_empty());
        assert_eq!(kq.dong.len(), 211);
        for d in &kq.dong {
            let b3 = mau.join("pdf_vanban").join(d.file_ra.file_name().unwrap());
            let n = so_trang_pdf(&b3).unwrap();
            assert_eq!(d.so_trang, n, "{}", b3.display());
            for t in 1..=n {
                assert_eq!(hash_anh_trang(&d.file_ra, t), hash_anh_trang(&b3, t), "{} trang {t}", b3.display());
            }
        }
        let _ = std::fs::remove_dir_all(&ra);
    }

    /// Mẫu 2 (234 hồ sơ, nhãn tay): mỗi hồ sơ 1 thư mục giữ cấu trúc nguồn; tổng part = tổng văn bản theo dải cắt;
    /// hồ sơ không nhãn (4613, 4727) chép nguyên từng byte; log đủ dòng.
    #[test]
    #[ignore = "cần DEMA4_MAU2 + DEMA4_MAU2_NHAN, chạy ~1 phút"]
    fn tach_mau_2_cau_truc_thu_muc() {
        use super::super::nhan::{doc_file_nhan, tinh_dai};
        let nguon = PathBuf::from(std::env::var("DEMA4_MAU2").expect("DEMA4_MAU2"));
        let (bang, _) = doc_file_nhan(&std::fs::read_to_string(std::env::var("DEMA4_MAU2_NHAN").expect("DEMA4_MAU2_NHAN")).unwrap(), &|_| None).unwrap();
        let (gui, _n) = std::sync::mpsc::channel();
        let pdf = crate::chung::pdf::dem::tim_file_pdf(&nguon.to_string_lossy(), &AtomicBool::new(false), &gui);
        assert_eq!(pdf.len(), 234);
        // File nhãn mẫu 2 ghi đường dẫn tuyệt đối của máy khác → ghép theo tên file
        let ho_so: Vec<HoSoTach> = pdf
            .iter()
            .map(|p| {
                let ten = p.file_name().unwrap().to_string_lossy().to_string();
                let nhan = bang.iter().find(|(k, _)| k.rsplit(['/', '\\']).next() == Some(ten.as_str())).map(|(_, v)| v.clone()).unwrap_or_default();
                HoSoTach { pdf: p.clone(), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }
            })
            .collect();
        let tong_vb: usize = ho_so.iter().map(|h| tinh_dai(so_trang_pdf(&h.pdf).unwrap(), &h.nhan, &h.xoay).van_ban.len()).sum();
        let ra = std::env::temp_dir().join("dema4_tach_mau2");
        let _ = std::fs::remove_dir_all(&ra);
        let t0 = std::time::Instant::now();
        let kq = tach_thu_muc(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        println!("{} hồ sơ → {} part ({} chép nguyên) trong {:.1} s", ho_so.len(), kq.dong.len(), kq.sao_nguyen, t0.elapsed().as_secs_f64());
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(kq.dong.len(), tong_vb);
        assert_eq!(kq.sao_nguyen, 2, "4613 và 4727 không có nhãn");
        for h in &ho_so {
            let con = h.pdf.parent().unwrap().strip_prefix(&nguon).unwrap();
            let thu_muc_hs = ra.join(con).join(h.pdf.file_stem().unwrap());
            assert!(thu_muc_hs.is_dir(), "{}", thu_muc_hs.display());
        }
        let so_part: usize = walk_pdf(&ra);
        assert_eq!(so_part, tong_vb, "không có file thừa");
        assert_eq!(noi_dung_log(&kq.dong).lines().count(), tong_vb + 1);
        let _ = std::fs::remove_dir_all(&ra);
    }

    /// Mọi kiểu lưu: trang Trắng bị bỏ, Index cắt + bỏ, trang xoay mang /Rotate — đúng như nhãn trên giao diện.
    #[test]
    fn moi_kieu_luu_bo_trang_trang_index_va_ap_xoay() {
        for (i, ghi_ra) in super::dau_ra::GhiRa::TAT_CA.into_iter().enumerate() {
            let goc = thu_muc_tam(&format!("kieu_luu_{i}"));
            let nguon = goc.join("nguon");
            std::fs::create_dir_all(&nguon).unwrap();
            tao_pdf(&nguon.join("a.pdf"), 6);
            // Trắng 2 và 5, Index 3, xoay 6 → văn bản [1] và [4, 6]
            let nhan: BTreeMap<usize, Nhan> = [(2, Nhan::Trang), (3, Nhan::Index), (5, Nhan::Trang)].into_iter().collect();
            let xoay: BTreeMap<usize, Xoay> = [(6, Xoay { goc: 90, xac_nhan: false })].into_iter().collect();
            let ho_so = vec![HoSoTach { pdf: nguon.join("a.pdf"), nhan, xoay, thu_tu: Vec::new(), id: None }];
            let tuy = TuyChonTach { dau_ra: DauRa { ghi_ra, ..DauRa::default() }, ghi_de_goc: true, ..Default::default() };
            let kq = tach_thu_muc_voi(&nguon, &goc.join("ra"), &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy).unwrap();
            assert!(kq.loi.is_empty(), "{ghi_ra:?}: {:?}", kq.loi);
            let ra: Vec<Vec<String>> = kq.dong.iter().map(|d| chu_cac_trang(&d.file_ra)).collect();
            assert_eq!(ra, vec![vec!["Trang 1".to_string()], vec!["Trang 4".to_string(), "Trang 6".to_string()]], "{ghi_ra:?}");
            let doc = PdfDocument::open(kq.dong[1].file_ra.to_str().unwrap()).unwrap();
            assert_eq!(doc.find_page(1).unwrap().get_dict("Rotate").unwrap().unwrap().as_int().unwrap(), 90, "{ghi_ra:?}");
            let _ = std::fs::remove_dir_all(&goc);
        }
    }

    fn walk_pdf(d: &Path) -> usize {
        std::fs::read_dir(d).unwrap().flatten().map(|m| if m.path().is_dir() { walk_pdf(&m.path()) } else { (m.path().extension().is_some_and(|e| e == "pdf")) as usize }).sum()
    }
}

