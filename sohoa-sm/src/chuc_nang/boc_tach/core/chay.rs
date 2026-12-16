//! Đọc 1 file PDF (1 yêu cầu mỗi file: PDF các trang cần đọc, hoặc ảnh 1 trang) và hàng đợi nhiều file chạy song song
//! trên luồng nền.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use super::anh::{jpeg_trang, CauHinhAnh};
use super::cau_lenh::cau_lenh;
use super::chuan_hoa::chuan_hoa;
use super::doc_json;
use super::loai_tai_lieu::{LayTrang, LoaiTaiLieu};
use super::mo_hinh::{LoiDoc, MoHinhDoc};

/// Kết quả 1 file.
#[derive(Debug, Clone, PartialEq)]
pub struct KetQua {
    pub so_trang: usize,
    /// Giá trị đã chuẩn hoá, theo thứ tự trường của loại tài liệu.
    pub gia_tri: Vec<String>,
    /// Câu trả lời thô từng trang đã đọc (trang, nội dung) — ghi log để soát khi mô hình trả sai.
    pub tho: Vec<(usize, String)>,
    pub thoi_gian: Duration,
    /// Trang mô hình không trả JSON (các trang khác vẫn dùng được) → file cần Kiểm tra.
    pub loi_trang: Vec<usize>,
    /// Token (vào, ra) các trang của file này (máy chủ không báo `usage` → 0).
    pub token: (u64, u64),
    /// Tên mô hình đã đọc file này (chạy nhiều mô hình); trống = mô hình duy nhất của lần chạy.
    pub mo_hinh: String,
    /// Điểm tin cậy từng ô, cùng thứ tự `gia_tri` (`None` = không có điểm).
    pub diem: Vec<Option<super::diem_tin_cay::DiemO>>,
    /// Bật đối chiếu OCR mà không đối chiếu được: "Không đối chiếu được OCR: …" (giá trị / điểm khác vẫn dùng được).
    pub canh_bao_ocr: Option<String>,
    /// Vùng giá trị từng ô trên trang PDF theo đối chiếu OCR (cùng thứ tự `gia_tri`; trống = không có).
    pub vung: Vec<Option<super::doi_chieu_ocr::VungOcr>>,
}

impl KetQua {
    /// Số trường có giá trị (hiện "x/6" ở cột Trường).
    pub fn so_co(&self) -> usize {
        self.gia_tri.iter().filter(|g| !g.is_empty()).count()
    }
}

/// Số lần thử lại khi quá tải (429 / 503) và khi lỗi mạng.
const THU_LAI_QUA_TAI: u32 = 3;
const THU_LAI_MANG: u32 = 1;

/// Gọi mô hình, thử lại khi quá tải (chờ `Retry-After`, không có: 2, 4, 8 s) / lỗi mạng (1 lần). `dung` bật → thôi chờ.
fn goi(mo_hinh: &dyn MoHinhDoc, cl: &str, jpeg: &[u8], dung: &AtomicBool) -> Result<String, LoiDoc> {
    let (mut qua_tai, mut mang) = (0, 0);
    loop {
        match mo_hinh.doc(cl, jpeg) {
            Err(LoiDoc::QuaTai { cho }) if qua_tai < THU_LAI_QUA_TAI => {
                let cho = cho.unwrap_or(Duration::from_secs(2 << qua_tai));
                qua_tai += 1;
                let het = Instant::now() + cho;
                while Instant::now() < het {
                    if dung.load(Ordering::Relaxed) {
                        return Err(LoiDoc::DaDung);
                    }
                    std::thread::sleep(Duration::from_millis(100).min(het - Instant::now()));
                }
            }
            Err(LoiDoc::Mang(_)) if mang < THU_LAI_MANG => mang += 1,
            // Nhịp gửi bị huỷ vì bấm Dừng (không phải quá tải thật)
            Err(LoiDoc::QuaTai { .. }) if dung.load(Ordering::Relaxed) => return Err(LoiDoc::DaDung),
            kq => return kq,
        }
    }
}

/// File nằm trên kho public: "đường dẫn" là URL (`https://…`) — đọc thẳng qua URL, không tải về máy.
pub fn la_url(pdf: &Path) -> Option<&str> {
    pdf.to_str().filter(|s| s.starts_with("https://") || s.starts_with("http://"))
}

/// Các trang gửi mô hình đọc cho 1 file máy (`so_trang` trang) và PDF các trang đó (`None` = gửi ảnh 1 trang). Dùng
/// chung cho mô hình đọc và đối chiếu OCR (OCR đúng các trang đã gửi mô hình).
pub(crate) struct TrangGui {
    pub trang: Vec<usize>,
    pub pdf: Option<Vec<u8>>,
}

/// Chọn trang gửi mô hình đọc theo lựa chọn trang (`anh.trang`, trống = cả file): mô hình nhận PDF + đầu vào gửi PDF →
/// PDF các trang chọn; quá giới hạn dung lượng → 4 trang đầu + trang cuối; vẫn quá / gửi ảnh → ảnh trang đầu của lựa
/// chọn (`cuối` = trang cuối, `3-5` = trang 3; trống = trang 1).
pub(crate) fn chon_trang_gui(pdf: &Path, so_trang: usize, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc) -> Result<TrangGui, LoiDoc> {
    let chon = crate::chuc_nang::tach_van_ban::core::cat_nang_cao::trang_theo_chuoi(&anh.trang, so_trang);
    if chon.is_empty() {
        return Err(LoiDoc::File(if so_trang == 0 { "PDF không có trang nào".into() } else { format!("Không có trang nào theo \"{}\" (PDF {so_trang} trang)", anh.trang.trim()) }));
    }
    if anh.gui_pdf && !mo_hinh.chi_anh() && mo_hinh.nhan_pdf() {
        for trang in [chon.clone(), dau_4_cuoi_1(so_trang)] {
            if let Some(b) = pdf_cac_trang(pdf, &trang, so_trang) {
                return Ok(TrangGui { trang, pdf: Some(b) });
            }
        }
    }
    Ok(TrangGui { trang: vec![chon[0]], pdf: None })
}

/// Trang mô hình đọc của file `pdf` (`ban_may`: bản trên máy, URL thì là bản đã tải về, `so_trang` trang): URL mà mô
/// hình đọc thẳng (không chỉ đọc ảnh) = cả file; còn lại như `chon_trang_gui`.
pub(crate) fn trang_mo_hinh_doc(pdf: &Path, ban_may: &Path, so_trang: usize, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc) -> Result<Vec<usize>, LoiDoc> {
    if la_url(pdf).is_some() && !mo_hinh.chi_anh() {
        return Ok((1..=so_trang).collect());
    }
    Ok(chon_trang_gui(ban_may, so_trang, anh, mo_hinh)?.trang)
}

/// Đọc 1 file (xem `doc_file_mo_hinh`); mô hình bật đối chiếu OCR thì OCR đúng các trang đã gửi mô hình, song song trên
/// luồng riêng, rồi gộp điểm. OCR lỗi không làm hỏng kết quả đọc (chỉ ghi "Không đối chiếu được OCR: …"); mô hình đọc
/// lỗi thì bỏ OCR.
/// Panic trong lúc đọc (thư viện PDF / ảnh) chỉ thành lỗi của file này, không làm đổ luồng chạy lô.
pub fn doc_file(pdf: &Path, loai: &LoaiTaiLieu, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc, dung: &AtomicBool) -> Result<KetQua, LoiDoc> {
    crate::chung::chan_panic::chay("đọc file", || Ok(doc_file_khong_chan(pdf, loai, anh, mo_hinh, dung))).unwrap_or_else(|e| Err(LoiDoc::File(e)))
}

fn doc_file_khong_chan(pdf: &Path, loai: &LoaiTaiLieu, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc, dung: &AtomicBool) -> Result<KetQua, LoiDoc> {
    let Some(ocr) = mo_hinh.bo_doc_ocr() else {
        return doc_file_mo_hinh(pdf, loai, anh, mo_hinh, dung);
    };
    let bat_dau = Instant::now();
    let mo_hinh_loi = AtomicBool::new(false);
    std::thread::scope(|s| {
        let viec = s.spawn(|| ocr.ocr_file(pdf, &|ban_may, so_trang| trang_mo_hinh_doc(pdf, ban_may, so_trang, anh, mo_hinh).map_err(|e| e.to_string()), &|| mo_hinh_loi.load(Ordering::Relaxed)));
        let kq = doc_file_mo_hinh(pdf, loai, anh, mo_hinh, dung);
        mo_hinh_loi.store(kq.is_err(), Ordering::Relaxed);
        let van_ban = viec.join().unwrap_or_else(|_| Err("luồng OCR dừng bất thường".into()));
        let mut kq = kq?;
        super::doi_chieu_ocr::ap_dung(&mut kq, loai, van_ban);
        kq.thoi_gian = bat_dau.elapsed();
        Ok(kq)
    })
}

/// Đọc 1 file trong 1 yêu cầu: mô hình nhận PDF + đầu vào gửi PDF → PDF các trang chọn (trống = cả file); còn lại gửi
/// ảnh 1 trang (trang đầu của lựa chọn, trống = trang 1). Chuẩn hoá giá trị theo trường của loại tài liệu.
fn doc_file_mo_hinh(pdf: &Path, loai: &LoaiTaiLieu, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc, dung: &AtomicBool) -> Result<KetQua, LoiDoc> {
    let bat_dau = Instant::now();
    // Bỏ phần token luồng này còn lại từ file trước (lần đọc trước lỗi giữa chừng)
    super::mo_hinh::DemToken::lay_cua_luong();
    if let Some(url) = la_url(pdf) {
        if !mo_hinh.chi_anh() {
            match doc_url(url, loai, mo_hinh, dung, bat_dau) {
                // Mô hình không tự tải được file quá lớn (Vertex: tối đa 15 MB qua URL ngoài GCS): tải về máy, gửi các trang cần đọc
                Err(LoiDoc::May(400, m)) if url_qua_lon(url, &m) => {}
                kq => return kq,
            }
        }
        // Mô hình chỉ đọc ảnh không tự tải được PDF (hoặc file quá lớn để đọc qua URL): tải về máy rồi đọc như file máy
        let tam = TepTam::tai(url).map_err(LoiDoc::Mang)?;
        let mut kq = doc_file_mo_hinh(&tam.0, loai, anh, mo_hinh, dung)?;
        kq.thoi_gian = bat_dau.elapsed();
        return Ok(kq);
    }
    let doc = mupdf::pdf::PdfDocument::open(pdf.to_string_lossy().as_ref()).map_err(|e| LoiDoc::File(format!("Không mở được PDF: {e}")))?;
    let so_trang = doc.page_count().map_err(|e| LoiDoc::File(format!("Không đọc được số trang: {e}")))? as usize;
    crate::chung::pdf::kiem_tra::trang_hong(&doc, so_trang).map_err(LoiDoc::File)?;
    let gui = chon_trang_gui(pdf, so_trang, anh, mo_hinh)?;
    // Gửi PDF các trang đã chọn trong 1 yêu cầu
    if let Some(pdf_con) = gui.pdf {
        let cl = super::cau_lenh::them_khung(super::cau_lenh::cau_lenh_ca_file(loai), loai, mo_hinh.xin_khung(), false);
        let mut kq = doc_ca_file(|| mo_hinh.doc_pdf(&cl, &pdf_con), loai, dung, bat_dau, &gui.trang)?;
        kq.so_trang = so_trang;
        return Ok(kq);
    }
    // Gửi ảnh: chỉ 1 trang
    let trang = [gui.trang[0]];
    let mut tho = Vec::new();
    let mut theo_trang = Vec::new();
    let mut loi_trang = Vec::new();
    let bien: Vec<&str> = loai.truong.iter().map(|t| t.bien.as_str()).collect();
    let mut logprobs = None;
    for &t in &trang {
        let jpeg = jpeg_trang(&doc, t, anh).map_err(LoiDoc::File)?;
        super::mo_hinh::lay_logprobs_luong();
        let tl = goi(mo_hinh, &super::cau_lenh::them_khung(cau_lenh(loai, t, so_trang), loai, mo_hinh.xin_khung(), true), &jpeg, dung)?;
        if logprobs.is_none() {
            logprobs = super::mo_hinh::lay_logprobs_luong();
        }
        // 1 trang không trả JSON: giữ kết quả các trang khác (đã tốn lượt gọi), đánh dấu cần Kiểm tra
        match doc_json::doc_khop(&tl, &bien) {
            Some(m) => theo_trang.push(m),
            None => {
                loi_trang.push(t);
                theo_trang.push(serde_json::Map::new());
            }
        }
        tho.push((t, tl));
    }
    if loi_trang.len() == trang.len() {
        return Err(LoiDoc::TraLoi(if trang.len() == 1 { format!("Mô hình không trả JSON ở trang {}", trang[0]) } else { "Mô hình không trả JSON ở trang nào".into() }));
    }
    let gia_tri = loai
        .truong
        .iter()
        .map(|tr| {
            let uu_tien = if tr.lay_trang() == LayTrang::Cuoi { theo_trang.len() - 1 } else { 0 };
            let lay = |i: usize| chuan_hoa(&doc_json::chuoi(&theo_trang[i], &tr.bien), tr);
            let g = lay(uu_tien);
            if !g.is_empty() {
                return g;
            }
            (0..theo_trang.len()).filter(|&i| i != uu_tien).map(lay).find(|g| !g.is_empty()).unwrap_or_default()
        })
        .collect::<Vec<String>>();
    // Điểm tin cậy chấm theo câu trả lời trang đầu (mỗi file hiện chỉ gửi 1 trang ảnh)
    let diem = super::diem_tin_cay::cham(loai, tho.first().map_or("", |t| t.1.as_str()), logprobs.as_deref(), &gia_tri);
    // Khung mô hình tự ước lượng (nếu đã xin): theo câu trả lời trang đã gửi; chỉ dùng để tô, không vào giá trị
    let vung = super::doi_chieu_ocr::vung_mo_hinh(loai, &theo_trang[0], &gia_tri, &trang);
    Ok(KetQua { so_trang, gia_tri, tho, thoi_gian: bat_dau.elapsed(), loi_trang, token: super::mo_hinh::DemToken::lay_cua_luong(), mo_hinh: String::new(), diem, canh_bao_ocr: None, vung })
}

/// Lỗi 400 khi mô hình tự tải file ở `url` vì file vượt giới hạn dung lượng (Vertex báo "exceeded the size limit"; file rất
/// lớn chỉ báo "invalid argument"). URL Google Cloud Storage đọc thẳng bucket, không thuộc trường hợp này.
fn url_qua_lon(url: &str, loi: &str) -> bool {
    let l = loi.to_lowercase();
    !url.starts_with("https://storage.googleapis.com/") && (l.contains("size limit") || l.contains("invalid argument"))
}

/// Đọc cả file PDF ở `url` trong 1 yêu cầu: mô hình tự tải file; số trang lấy theo mô hình đếm (không có thì 0).
fn doc_url(url: &str, loai: &LoaiTaiLieu, mo_hinh: &dyn MoHinhDoc, dung: &AtomicBool, bat_dau: Instant) -> Result<KetQua, LoiDoc> {
    let cl = super::cau_lenh::them_khung(super::cau_lenh::cau_lenh_ca_file(loai), loai, mo_hinh.xin_khung(), false);
    doc_ca_file(|| mo_hinh.doc_url(&cl, url), loai, dung, bat_dau, &[])
}

/// 4 trang đầu + trang cuối (PDF cả file quá lớn để gửi kèm).
fn dau_4_cuoi_1(so_trang: usize) -> Vec<usize> {
    let mut t: Vec<usize> = (1..=so_trang.min(4)).collect();
    if so_trang > 4 {
        t.push(so_trang);
    }
    t
}

/// File PDF tải tạm từ URL (mô hình chỉ đọc ảnh); tự xoá khi xong.
pub(crate) struct TepTam(pub(crate) PathBuf);

impl TepTam {
    pub(crate) fn tai(url: &str) -> Result<Self, String> {
        static DEM: AtomicUsize = AtomicUsize::new(0);
        let duong = std::env::temp_dir().join(format!("sohoa_bt_{}_{}.pdf", std::process::id(), DEM.fetch_add(1, Ordering::Relaxed)));
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).http_status_as_error(false).build().into();
        let mut tl = agent.get(url).call().map_err(|e| format!("Tải file từ kho lỗi: {e}"))?;
        if !tl.status().is_success() {
            return Err(format!("Tải file từ kho lỗi: HTTP {}", tl.status().as_u16()));
        }
        let bytes = tl.body_mut().with_config().limit(1 << 30).read_to_vec().map_err(|e| format!("Tải file từ kho lỗi: {e}"))?;
        std::fs::write(&duong, bytes).map_err(|e| format!("Không ghi được file tạm: {e}"))?;
        Ok(Self(duong))
    }
}

impl Drop for TepTam {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// PDF chỉ gồm các trang `trang` (đánh số từ 1) của file `pdf`; đủ mọi trang thì lấy nguyên file. `None` khi không tách
/// được hoặc quá 15 MB (giới hạn dữ liệu gửi kèm của Vertex).
pub(crate) fn pdf_cac_trang(pdf: &Path, trang: &[usize], so_trang: usize) -> Option<Vec<u8>> {
    pdf_cac_trang_toi_da(pdf, trang, so_trang, 15 << 20)
}

/// Như `pdf_cac_trang` với giới hạn dung lượng `toi_da` byte.
pub(crate) fn pdf_cac_trang_toi_da(pdf: &Path, trang: &[usize], so_trang: usize, toi_da: usize) -> Option<Vec<u8>> {
    if trang.len() == so_trang {
        return std::fs::read(pdf).ok().filter(|b| b.len() <= toi_da);
    }
    let mut d = lopdf::Document::load(pdf).ok()?;
    let bo: Vec<u32> = (1..=so_trang as u32).filter(|t| !trang.contains(&(*t as usize))).collect();
    d.delete_pages(&bo);
    d.prune_objects();
    let mut ra = Vec::new();
    d.save_to(&mut ra).ok()?;
    Some(ra).filter(|b| b.len() <= toi_da)
}

/// 1 yêu cầu đọc cả file (URL hoặc PDF gửi kèm), có thử lại khi quá tải / lỗi mạng; bóc JSON theo câu lệnh cả file.
/// `trang_gui`: các trang của file gốc đã gửi theo thứ tự (trống = cả file) — quy số trang khung mô hình ước lượng.
fn doc_ca_file(goi: impl Fn() -> Result<String, LoiDoc>, loai: &LoaiTaiLieu, dung: &AtomicBool, bat_dau: Instant, trang_gui: &[usize]) -> Result<KetQua, LoiDoc> {
    let (mut qua_tai, mut mang) = (0, 0);
    super::mo_hinh::lay_logprobs_luong();
    let tl = loop {
        match goi() {
            Err(LoiDoc::QuaTai { cho }) if qua_tai < THU_LAI_QUA_TAI => {
                qua_tai += 1;
                if !nghi(cho.unwrap_or(Duration::from_secs(2 << qua_tai)), dung) {
                    return Err(LoiDoc::DaDung);
                }
            }
            Err(LoiDoc::Mang(_)) if mang < THU_LAI_MANG => {
                mang += 1;
                if !nghi(Duration::from_secs(1), dung) {
                    return Err(LoiDoc::DaDung);
                }
            }
            Err(LoiDoc::QuaTai { .. }) if dung.load(Ordering::Relaxed) => return Err(LoiDoc::DaDung),
            kq => break kq?,
        }
    };
    let mut bien: Vec<&str> = loai.truong.iter().map(|t| t.bien.as_str()).collect();
    bien.push(super::cau_lenh::TRUONG_SO_TRANG);
    let Some(m) = doc_json::doc_khop(&tl, &bien) else {
        return Err(LoiDoc::TraLoi("Mô hình không trả JSON cho file này".into()));
    };
    let so_trang = doc_json::chuoi(&m, super::cau_lenh::TRUONG_SO_TRANG).chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
    let gia_tri: Vec<String> = loai.truong.iter().map(|tr| chuan_hoa(&doc_json::chuoi(&m, &tr.bien), tr)).collect();
    let diem = super::diem_tin_cay::cham(loai, &tl, super::mo_hinh::lay_logprobs_luong().as_deref(), &gia_tri);
    let vung = super::doi_chieu_ocr::vung_mo_hinh(loai, &m, &gia_tri, trang_gui);
    Ok(KetQua { so_trang, gia_tri, tho: vec![(0, tl)], thoi_gian: bat_dau.elapsed(), loi_trang: vec![], token: super::mo_hinh::DemToken::lay_cua_luong(), mo_hinh: String::new(), diem, canh_bao_ocr: None, vung })
}

/// Chờ `cho` (thôi chờ khi bấm Dừng); `false` = đã dừng.
fn nghi(cho: Duration, dung: &AtomicBool) -> bool {
    let het = Instant::now() + cho;
    while Instant::now() < het {
        if dung.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100).min(het.saturating_duration_since(Instant::now())));
    }
    true
}

#[derive(Debug, Clone, PartialEq)]
pub enum SuKien {
    /// Bắt đầu đọc file thứ i (chỉ số trong danh sách gửi vào).
    BatDau(usize),
    Xong(usize, KetQua),
    Loi(usize, String),
    /// Hàng đợi dừng sớm (sai khoá, mất kết nối liên tiếp); các file chưa đọc giữ nguyên.
    DungSom(String),
    /// Chạy nhiều mô hình: 1 mô hình bị loại khỏi lần chạy (lý do); file của nó chuyển mô hình khác.
    LoaiMoHinh(String),
    /// Luôn gửi cuối cùng.
    HetHang,
}

/// Mất kết nối liên tiếp bao nhiêu file thì dừng hàng đợi.
const LOI_MANG_LIEN_TIEP: usize = 3;

/// Chạy hàng đợi `files` (chỉ số, đường dẫn) với `song_song` luồng; chặn tới khi xong — gọi trong luồng nền.
/// `dung` bật → không lấy file mới (file đang đọc đọc nốt).
pub fn chay_hang(files: &[(usize, PathBuf)], loai: &LoaiTaiLieu, anh: &CauHinhAnh, mo_hinh: &dyn MoHinhDoc, song_song: usize, dung: &AtomicBool, gui: &Sender<SuKien>) {
    let tiep = AtomicUsize::new(0);
    let mang_lien_tiep = AtomicUsize::new(0);
    let dung_som = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..song_song.clamp(1, 16).min(files.len().max(1)) {
            s.spawn(|| loop {
                if dung.load(Ordering::Relaxed) || dung_som.load(Ordering::Relaxed) {
                    return;
                }
                let Some((i, pdf)) = files.get(tiep.fetch_add(1, Ordering::Relaxed)) else { return };
                let _ = gui.send(SuKien::BatDau(*i));
                match doc_file(pdf, loai, anh, mo_hinh, dung) {
                    Ok(kq) => {
                        mang_lien_tiep.store(0, Ordering::Relaxed);
                        let _ = gui.send(SuKien::Xong(*i, kq));
                    }
                    Err(e) => {
                        let _ = gui.send(SuKien::Loi(*i, e.to_string()));
                        let ly_do = match &e {
                            LoiDoc::Khoa(_) => Some(e.to_string()),
                            LoiDoc::Mang(_) if mang_lien_tiep.fetch_add(1, Ordering::Relaxed) + 1 >= LOI_MANG_LIEN_TIEP => {
                                Some(format!("Mất kết nối {LOI_MANG_LIEN_TIEP} file liên tiếp — kiểm tra máy chủ / mạng rồi Chạy lại"))
                            }
                            _ => None,
                        };
                        if let Some(l) = ly_do {
                            if !dung_som.swap(true, Ordering::Relaxed) {
                                let _ = gui.send(SuKien::DungSom(l));
                            }
                        }
                    }
                }
            });
        }
    });
    let _ = gui.send(SuKien::HetHang);
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::co_san;
    use super::*;
    use std::sync::mpsc;
    use std::sync::Mutex;

    /// Mô hình giả: trả lời theo câu lệnh (biết trang đầu / cuối / file) qua hàm do test đặt; đếm số lần gọi.
    struct Gia<F: Fn(&str) -> Result<String, LoiDoc> + Send + Sync> {
        f: F,
        so_lan: Mutex<usize>,
        /// Nhận PDF gửi kèm / chỉ đọc ảnh.
        pdf: bool,
        anh: bool,
        /// Số trang của từng PDF đã nhận.
        trang_pdf: Mutex<Vec<usize>>,
        /// Đối chiếu OCR / xin khung vùng giá trị.
        ocr: Option<super::super::ocr_document_ai::BoDocOcr>,
        khung: bool,
    }
    impl<F: Fn(&str) -> Result<String, LoiDoc> + Send + Sync> MoHinhDoc for Gia<F> {
        fn doc(&self, cl: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
            assert_eq!(&jpeg[..2], [0xFF, 0xD8]);
            *self.so_lan.lock().unwrap() += 1;
            (self.f)(cl)
        }
        fn nhan_pdf(&self) -> bool {
            self.pdf
        }
        fn chi_anh(&self) -> bool {
            self.anh
        }
        fn doc_pdf(&self, cl: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
            *self.so_lan.lock().unwrap() += 1;
            self.trang_pdf.lock().unwrap().push(lopdf::Document::load_mem(pdf).unwrap().get_pages().len());
            (self.f)(cl)
        }
        fn bo_doc_ocr(&self) -> Option<&super::super::ocr_document_ai::BoDocOcr> {
            self.ocr.as_ref()
        }
        fn xin_khung(&self) -> bool {
            self.khung
        }
    }
    fn gia<F: Fn(&str) -> Result<String, LoiDoc> + Send + Sync>(f: F) -> Gia<F> {
        Gia { f, so_lan: Mutex::new(0), pdf: false, anh: false, trang_pdf: Mutex::new(vec![]), ocr: None, khung: false }
    }

    fn thu_muc(ten: &str, files: &[(&str, usize)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_bt_{ten}_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (f, n) in files {
            crate::chung::thu_nghiem::tao_pdf(&d.join(f), *n);
        }
        d
    }

    const TRANG_DAU: &str = r#"{"loai_van_ban": "Loại văn bản: Báo cáo", "so_ky_hieu": "Số 36/BC-NTTS", "ngay_thang": "6 tháng 4 năm 2015", "tac_gia": "Chi cục A", "trich_yeu": "Kết quả thực hiện", "nguoi_ky": ""}"#;
    const TRANG_CUOI: &str = r#"{"loai_van_ban": "", "so_ky_hieu": "", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "NGUYỄN VĂN A"}"#;

    #[test]
    fn khung_mo_hinh_va_ocr_loi_khong_hong_ket_qua() {
        let d = thu_muc("khung", &[("a.pdf", 2)]);
        let co_khung = TRANG_DAU.replace(r#""nguoi_ky": """#, r#""nguoi_ky": "", "so_ky_hieu_box_2d": [100, 200, 150, 600], "tac_gia_box_2d": [5, 5]"#);
        let mut m = gia(move |cl| Ok(if cl.contains("_box_2d") { co_khung.clone() } else { TRANG_DAU.into() }));
        let anh = CauHinhAnh { canh_toi_da: 300, ..Default::default() };
        let doc = |m: &dyn MoHinhDoc| doc_file(&d.join("a.pdf"), &co_san()[0], &anh, m, &AtomicBool::new(false)).unwrap();
        // Tắt OCR, không xin khung: không gọi gì thêm, không vùng
        let goc = doc(&m);
        assert!(goc.vung.iter().all(Option::is_none) && goc.canh_bao_ocr.is_none());
        // Xin khung: giá trị không đổi, ô có khung đúng dạng mới có vùng (đánh dấu ước lượng)
        m.khung = true;
        let kq = doc(&m);
        assert_eq!(kq.gia_tri, goc.gia_tri, "khung không lẫn vào giá trị");
        assert!(kq.vung[1].as_ref().is_some_and(|v| v.uoc_luong && v.trang == 1));
        assert_eq!(kq.vung[3], None, "khung sai dạng bỏ qua");
        // Bật OCR nhưng Document AI không gọi được: dòng vẫn có giá trị / điểm / khung, chỉ thêm cảnh báo
        m.ocr = Some(super::super::ocr_document_ai::BoDocOcr { goc: "http://127.0.0.1:9".into(), token_san: Some(("tk".into(), "du-an".into())), ..super::super::ocr_document_ai::BoDocOcr::moi("", "us/1") });
        let kq = doc(&m);
        assert_eq!(kq.gia_tri, goc.gia_tri);
        assert!(kq.canh_bao_ocr.as_deref().is_some_and(|c| c.starts_with("Không đối chiếu được OCR: ")), "{:?}", kq.canh_bao_ocr);
        assert!(kq.vung[1].as_ref().is_some_and(|v| v.uoc_luong));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gui_anh_chi_1_trang_theo_lua_chon() {
        let d = thu_muc("anh1", &[("a.pdf", 4)]);
        let m = gia(|cl| Ok(if cl.contains("TRANG ĐẦU") { TRANG_DAU.into() } else { format!("```json\n{TRANG_CUOI}\n```") }));
        let anh = |trang: &str| CauHinhAnh { canh_toi_da: 300, trang: trang.into(), ..Default::default() };
        let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &anh(""), &m, &AtomicBool::new(false)).unwrap();
        assert_eq!(kq.so_trang, 4);
        assert_eq!(kq.gia_tri, ["Báo cáo", "36/BC-NTTS", "06/04/2015", "Chi cục A", "Kết quả thực hiện", ""], "trống = trang đầu, trường trang cuối để trống");
        assert_eq!(kq.tho.iter().map(|t| t.0).collect::<Vec<_>>(), [1]);
        assert_eq!(*m.so_lan.lock().unwrap(), 1, "1 yêu cầu mỗi file");
        for (chuoi, trang) in [("cuối", 4), ("3-4", 3), ("2", 2), ("đầu, cuối", 1)] {
            let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &anh(chuoi), &m, &AtomicBool::new(false)).unwrap();
            assert_eq!(kq.tho.iter().map(|t| t.0).collect::<Vec<_>>(), [trang], "{chuoi}");
        }
        assert_eq!(kq.gia_tri[5], "");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gui_pdf_ca_file_hoac_dai_trang_1_yeu_cau() {
        let d = thu_muc("pdf", &[("a.pdf", 6)]);
        let ca_file = r#"{"loai_van_ban": "Báo cáo", "so_ky_hieu": "Số 36/BC-NTTS", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "NGUYỄN VĂN A", "so_trang": "6"}"#;
        let mut m = gia(|_| Ok(ca_file.into()));
        m.pdf = true;
        let anh = |trang: &str| CauHinhAnh { canh_toi_da: 300, gui_pdf: true, trang: trang.into(), ..Default::default() };
        let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &anh(""), &m, &AtomicBool::new(false)).unwrap();
        assert_eq!((kq.so_trang, kq.gia_tri[1].as_str(), kq.gia_tri[5].as_str()), (6, "36/BC-NTTS", "NGUYỄN VĂN A"));
        doc_file(&d.join("a.pdf"), &co_san()[0], &anh("2-3, cuối"), &m, &AtomicBool::new(false)).unwrap();
        assert_eq!(*m.trang_pdf.lock().unwrap(), [6, 3], "trống = cả file; dải = đúng các trang đó");
        assert_eq!(*m.so_lan.lock().unwrap(), 2, "mỗi file 1 yêu cầu");
        // Đầu vào chọn ảnh → gửi ảnh dù mô hình nhận PDF
        let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &CauHinhAnh { gui_pdf: false, ..anh("") }, &m, &AtomicBool::new(false)).unwrap();
        assert_eq!(kq.tho.iter().map(|t| t.0).collect::<Vec<_>>(), [1]);
        // Mô hình chỉ đọc ảnh (Vintern) → ảnh trang đầu của dải, không gửi PDF
        m.anh = true;
        let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &anh("3-5"), &m, &AtomicBool::new(false)).unwrap();
        assert_eq!(kq.tho.iter().map(|t| t.0).collect::<Vec<_>>(), [3]);
        assert_eq!(m.trang_pdf.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn url_qua_lon_thi_tai_ve_may() {
        let u = "https://data.vd.com/a/1.pdf";
        assert!(url_qua_lon(u, "File content exceeded the size limit. max_bytes_fetched: 15728640"));
        assert!(url_qua_lon(u, "Request contains an invalid argument."));
        assert!(!url_qua_lon(u, "Model not found"));
        assert!(!url_qua_lon("https://storage.googleapis.com/b/1.pdf", "exceeded the size limit"), "GCS đọc thẳng bucket");
    }

    #[test]
    fn pdf_qua_lon_lay_4_trang_dau_va_trang_cuoi() {
        assert_eq!(dau_4_cuoi_1(20), [1, 2, 3, 4, 20]);
        assert_eq!(dau_4_cuoi_1(5), [1, 2, 3, 4, 5]);
        assert_eq!(dau_4_cuoi_1(3), [1, 2, 3]);
    }

    #[test]
    fn doc_file_khong_json_la_loi() {
        let d = thu_muc("khongjson", &[("a.pdf", 1)]);
        let m = gia(|_| Ok("Tôi không đọc được".into()));
        let e = doc_file(&d.join("a.pdf"), &co_san()[0], &CauHinhAnh { canh_toi_da: 300, ..Default::default() }, &m, &AtomicBool::new(false)).unwrap_err();
        assert_eq!(e, LoiDoc::TraLoi("Mô hình không trả JSON ở trang 1".into()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn qua_tai_cho_roi_thu_lai() {
        let d = thu_muc("quatai", &[("a.pdf", 1)]);
        let lan = Mutex::new(0);
        let m = gia(|_| {
            let mut l = lan.lock().unwrap();
            *l += 1;
            if *l <= 2 { Err(LoiDoc::QuaTai { cho: Some(Duration::ZERO) }) } else { Ok(TRANG_DAU.into()) }
        });
        let kq = doc_file(&d.join("a.pdf"), &co_san()[0], &CauHinhAnh { canh_toi_da: 300, ..Default::default() }, &m, &AtomicBool::new(false)).unwrap();
        assert_eq!(kq.gia_tri[1], "36/BC-NTTS");
        assert_eq!(*m.so_lan.lock().unwrap(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn chay(d: &Path, ten: &[&str], m: &dyn MoHinhDoc, song_song: usize) -> Vec<SuKien> {
        let files: Vec<(usize, PathBuf)> = ten.iter().enumerate().map(|(i, f)| (i, d.join(f))).collect();
        let (gui, nhan) = mpsc::channel();
        chay_hang(&files, &co_san()[0], &CauHinhAnh { canh_toi_da: 300, ..Default::default() }, m, song_song, &AtomicBool::new(false), &gui);
        drop(gui);
        nhan.iter().collect()
    }

    #[test]
    fn hang_doi_song_song_du_file_va_het_hang_cuoi() {
        let d = thu_muc("hang", &[("a.pdf", 1), ("b.pdf", 2), ("c.pdf", 1)]);
        let sk = chay(&d, &["a.pdf", "b.pdf", "khong_co.pdf", "c.pdf"], &gia(|_| Ok(TRANG_DAU.into())), 2);
        assert_eq!(sk.last(), Some(&SuKien::HetHang));
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKien::BatDau(_))).count(), 4);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKien::Xong(..))).count(), 3);
        assert!(sk.iter().any(|s| matches!(s, SuKien::Loi(2, e) if e.contains("Không mở được PDF"))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sai_khoa_dung_hang_doi() {
        let d = thu_muc("khoa", &[("a.pdf", 1), ("b.pdf", 1), ("c.pdf", 1)]);
        let sk = chay(&d, &["a.pdf", "b.pdf", "c.pdf"], &gia(|_| Err(LoiDoc::Khoa("API key not valid".into()))), 1);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKien::BatDau(_))).count(), 1, "dừng ngay sau file đầu");
        assert!(sk.iter().any(|s| matches!(s, SuKien::DungSom(l) if l.contains("Khoá API"))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mat_ket_noi_3_file_lien_tiep_thi_dung() {
        let d = thu_muc("mang", &[("a.pdf", 1), ("b.pdf", 1), ("c.pdf", 1), ("e.pdf", 1)]);
        let m = gia(|_| Err(LoiDoc::Mang("connection refused".into())));
        let sk = chay(&d, &["a.pdf", "b.pdf", "c.pdf", "e.pdf"], &m, 1);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKien::BatDau(_))).count(), 3);
        assert!(sk.iter().any(|s| matches!(s, SuKien::DungSom(_))));
        assert_eq!(*m.so_lan.lock().unwrap(), 6, "mỗi file thử lại 1 lần khi lỗi mạng");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Gọi mô hình thật 1 file: `DEMA4_BT_NCC` (noi_bo|chat_gpt|gemini|claude|open_router), `DEMA4_BT_DIA_CHI`,
    /// `DEMA4_BT_KHOA`, `DEMA4_BT_MODEL`, `DEMA4_BT_PDF`. Địa chỉ / khoá chỉ qua biến môi trường.
    #[test]
    #[ignore]
    fn goi_that() {
        use super::super::mo_hinh::{KetNoi, NhaCungCap};
        let bien = |k: &str| std::env::var(k).unwrap_or_default();
        let ncc: NhaCungCap = serde_json::from_value(serde_json::json!(bien("DEMA4_BT_NCC"))).unwrap_or(NhaCungCap::NoiBo);
        let kn = KetNoi::moi(ncc, &bien("DEMA4_BT_DIA_CHI"), &bien("DEMA4_BT_KHOA"), &bien("DEMA4_BT_MODEL"));
        let loai = &co_san()[0];
        let kq = doc_file(Path::new(&bien("DEMA4_BT_PDF")), loai, &CauHinhAnh { dpi: 150.0, canh_toi_da: 1600, chat_luong: 85, ..Default::default() }, &kn, &AtomicBool::new(false)).unwrap();
        for (t, tl) in &kq.tho {
            println!("--- trang {t} ---\n{tl}");
        }
        for (tr, g) in loai.truong.iter().zip(&kq.gia_tri) {
            println!("{:<14} {g}", tr.ten_cot);
        }
        println!("{}/{} trường · {} trang · {:.1} s", kq.so_co(), loai.truong.len(), kq.so_trang, kq.thoi_gian.as_secs_f32());
    }

    /// Gọi thật Gemini (Vertex AI express) với 1 PDF, lần lượt từng model trong danh sách có sẵn:
    /// DEMA4_GEMINI_KEY=<khoá> DEMA4_GEMINI_PDF=<file.pdf> [DEMA4_GEMINI_MODEL=<model>] [DEMA4_GEMINI_AISTUDIO=1].
    #[test]
    #[ignore]
    fn gemini_that_doc_1_pdf() {
        use crate::chuc_nang::boc_tach::core::mo_hinh::{KetNoi, NhaCungCap};
        let (Ok(khoa), Ok(pdf)) = (std::env::var("DEMA4_GEMINI_KEY"), std::env::var("DEMA4_GEMINI_PDF")) else { return };
        let ds: Vec<String> = std::env::var("DEMA4_GEMINI_MODEL").map_or_else(|_| NhaCungCap::Gemini.ds_model().iter().map(|m| m.to_string()).collect(), |m| vec![m]);
        let loai = &crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san()[0];
        let anh = crate::chung::cau_hinh::CauHinh::default().boc_tach.anh();
        for m in ds {
            let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", &khoa, &m);
            if std::env::var("DEMA4_GEMINI_AISTUDIO").is_err() {
                kn = kn.vertex();
            }
            kn.max_tokens = NhaCungCap::Gemini.max_tokens_mac_dinh();
            let bd = std::time::Instant::now();
            match doc_file(std::path::Path::new(&pdf), loai, &anh, &kn, &AtomicBool::new(false)) {
                Ok(kq) => {
                    eprintln!("✓ {m} ({:.1}s): {}/{} trường · {:?}", bd.elapsed().as_secs_f32(), kq.so_co(), loai.truong.len(), kq.gia_tri);
                    if std::env::var("DEMA4_GEMINI_THO").is_ok() {
                        kq.tho.iter().for_each(|(t, s)| eprintln!("  thô trang {t}: {s}"));
                    }
                }
                Err(e) => eprintln!("✗ {m}: {e}"),
            }
        }
    }
}
