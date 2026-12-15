//! Tab "Kiểm tra chữ ký": kiểm một file PDF hoặc cả thư mục (đệ quy) ở luồng nền, mỗi chữ ký một thẻ với từng mức
//! kiểm, và xuất báo cáo PDF. Kiểm tra không dùng lượt license: không gọi `bat_dau` / `ket_thuc`, hết lượt vẫn kiểm
//! được.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::kieu::{self, font, KieuNut};
use super::{ManKySo, Tab};
use crate::giao_dien::chu_de;
use crate::chuc_nang::ky_so::core::bao_cao::{dung_bao_cao, nhom_cua, nhom_file, DauBaoCao, KetQuaFile, NhomKq};
use crate::chuc_nang::ky_so::core::kiem_tra::{now_vietnam, verify_pdf, CheckState, PdfReport, RevocationStatus, SignatureKind, SignatureReport, VerifyOptions};

/// Độ sâu thư mục tối đa khi duyệt (chống vòng lặp liên kết).
const DO_SAU_TOI_DA: usize = 32;

/// Một file trong danh sách kiểm tra; `kq = None` là chưa kiểm xong.
pub(crate) struct MucKt {
    pub ten: String,
    pub duong: PathBuf,
    pub kq: Option<Result<PdfReport, String>>,
}

enum Tin {
    DanhSach(Result<Vec<(String, PathBuf)>, String>),
    Xong(usize, Result<PdfReport, String>),
}

/// Trạng thái của tab Kiểm tra.
pub(crate) struct TrangThaiKt {
    /// Thư mục / file đang kiểm.
    muc_tieu: Option<PathBuf>,
    pub(crate) ds: Vec<MucKt>,
    nhan: Option<Receiver<Tin>>,
    dung: Arc<AtomicBool>,
    /// Kiểm thu hồi chứng thư qua mạng (CRL / OCSP).
    pub(crate) thu_hoi: bool,
    pub(crate) mo_sau_khi_luu: bool,
    thoi_diem: String,
    /// Lọc các chữ ký của file đang xem theo kết luận (hàng nút tổng hợp).
    loc_ck: Option<NhomKq>,
    /// Chữ ký đang xem chi tiết: (file, thứ tự trong file).
    buoc: Option<(PathBuf, usize)>,
    loi: Option<String>,
    /// Đã có một lần kiểm chạy hết (để ghi Gần đây).
    pub(crate) da_kiem: bool,
    hop_luu: Option<Receiver<Option<PathBuf>>>,
    ghi: Option<Receiver<Result<PathBuf, String>>>,
}

impl Default for TrangThaiKt {
    fn default() -> Self {
        Self { muc_tieu: None, ds: Vec::new(), nhan: None, dung: Arc::new(AtomicBool::new(false)), thu_hoi: true, mo_sau_khi_luu: true, thoi_diem: String::new(), loc_ck: None, buoc: None, loi: None, da_kiem: false, hop_luu: None, ghi: None }
    }
}

/// Liệt kê PDF của một thư mục (đệ quy, kể cả thư mục `*_DaKySo`) hoặc một file; tên tương đối so với thư mục.
pub(crate) fn liet_ke(goc: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let la_pdf = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if goc.is_file() {
        let ten = goc.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return if la_pdf(goc) { Ok(vec![(ten, goc.to_owned())]) } else { Err("Không phải file PDF.".into()) };
    }
    fn duyet(dir: &Path, goc: &Path, sau: usize, ra: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
        let doc = std::fs::read_dir(dir).map_err(|e| format!("Không đọc được thư mục {}: {e}", dir.display()))?;
        for e in doc.flatten() {
            let p = e.path();
            let Ok(kieu) = e.file_type() else { continue };
            if kieu.is_dir() {
                if sau < DO_SAU_TOI_DA {
                    duyet(&p, goc, sau + 1, ra)?;
                }
            } else if kieu.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
                let ten = p.strip_prefix(goc).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                ra.push((ten, p));
            }
        }
        Ok(())
    }
    if !goc.is_dir() {
        return Err(format!("Không phải thư mục hoặc file PDF: {}", goc.display()));
    }
    let mut ra = Vec::new();
    duyet(goc, goc, 0, &mut ra)?;
    ra.sort_by_cached_key(|(t, _)| crate::chung::duong_dan::nfc(&t.to_lowercase()));
    Ok(ra)
}

fn kiem_mot(duong: &Path, thu_hoi: bool) -> Result<PdfReport, String> {
    let bytes = std::fs::read(duong).map_err(|e| format!("Không đọc được file: {e}"))?;
    verify_pdf(&bytes, VerifyOptions { check_revocation: thu_hoi }).map_err(|e| e.message)
}

impl TrangThaiKt {
    pub(crate) fn dat_lai(&mut self) {
        self.dung.store(true, Ordering::SeqCst);
        let (thu_hoi, mo) = (self.thu_hoi, self.mo_sau_khi_luu);
        *self = Self::default();
        self.thu_hoi = thu_hoi;
        self.mo_sau_khi_luu = mo;
    }

    pub(crate) fn dang_chay(&self) -> bool {
        self.nhan.is_some()
    }

    pub(crate) fn dem(&self, g: NhomKq) -> usize {
        self.ds.iter().filter(|m| m.kq.as_ref().is_some_and(|k| nhom_file(k) == g)).count()
    }

    /// Bắt đầu kiểm `muc_tieu` ở luồng nền (huỷ lần đang chạy nếu có).
    pub(crate) fn bat_dau(&mut self, muc_tieu: PathBuf, ctx: &egui::Context) {
        self.dat_lai();
        self.dung = Arc::new(AtomicBool::new(false));
        self.muc_tieu = Some(muc_tieu.clone());
        self.thoi_diem = now_vietnam().1;
        let (tx, rx) = mpsc::channel();
        self.nhan = Some(rx);
        let (dung, thu_hoi, ctx) = (self.dung.clone(), self.thu_hoi, ctx.clone());
        std::thread::spawn(move || chay_nen(&muc_tieu, thu_hoi, &dung, &tx, &ctx));
    }

    fn dung_lai(&mut self) {
        self.dung.store(true, Ordering::SeqCst);
    }

    fn nhan_tin(&mut self) {
        let Some(rx) = &self.nhan else { return };
        loop {
            match rx.try_recv() {
                Ok(Tin::DanhSach(Ok(ds))) => self.ds = ds.into_iter().map(|(ten, duong)| MucKt { ten, duong, kq: None }).collect(),
                Ok(Tin::DanhSach(Err(e))) => self.loi = Some(e),
                Ok(Tin::Xong(i, kq)) => {
                    if let Some(m) = self.ds.get_mut(i) {
                        m.kq = Some(kq);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.nhan = None;
                    self.da_kiem = !self.ds.is_empty() && self.ds.iter().all(|m| m.kq.is_some());
                    return;
                }
            }
        }
    }
}

fn chay_nen(muc_tieu: &Path, thu_hoi: bool, dung: &AtomicBool, tx: &Sender<Tin>, ctx: &egui::Context) {
    let ds = liet_ke(muc_tieu);
    let danh_sach: Vec<PathBuf> = ds.as_ref().map(|d| d.iter().map(|(_, p)| p.clone()).collect()).unwrap_or_default();
    if tx.send(Tin::DanhSach(ds)).is_err() {
        return;
    }
    ctx.request_repaint();
    for (i, p) in danh_sach.iter().enumerate() {
        if dung.load(Ordering::SeqCst) {
            return;
        }
        if tx.send(Tin::Xong(i, kiem_mot(p, thu_hoi))).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Dựng báo cáo và ghi ra `dich` (ghi file tạm rồi đổi tên).
pub(crate) fn ghi_bao_cao(dich: &Path, dau: &DauBaoCao, ds: &[KetQuaFile]) -> Result<(), String> {
    let pdf = dung_bao_cao(dau, ds).map_err(|e| e.message)?;
    let tam = dich.with_extension("pdf.tmp");
    std::fs::write(&tam, &pdf).map_err(|e| format!("Không ghi được báo cáo: {e}"))?;
    std::fs::rename(&tam, dich).map_err(|e| {
        let _ = std::fs::remove_file(&tam);
        format!("Không ghi được báo cáo: {e}")
    })
}

fn mau_nhom(g: NhomKq) -> Color32 {
    match g {
        NhomKq::HopLe => kieu::XANH_LA,
        NhomKq::KhongHopLe => kieu::DO,
        NhomKq::ChuaXacDinh => kieu::CAM,
        NhomKq::KhongCoChuKy => kieu::CHU_MO,
    }
}

fn dong_kiem(ui: &mut egui::Ui, trang_thai: CheckState, tieu_de: &str, chi_tiet: &str) {
    let mau = match trang_thai {
        CheckState::Ok => kieu::XANH_LA,
        CheckState::Warn | CheckState::Unknown => kieu::CAM,
        CheckState::Fail => kieu::DO,
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Vòng tròn tô màu 16 px, bên trong là ✓ / ! / ✕ nét trắng (như prototype)
        let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), Sense::hover());
        let tam = egui::pos2(o.center().x, o.top() + 9.0);
        let p = ui.painter();
        p.circle_filled(tam, 8.0, mau);
        let net = Stroke::new(1.6, Color32::WHITE);
        let d = |x: f32, y: f32| tam + egui::vec2(x, y);
        match trang_thai {
            CheckState::Ok => {
                p.add(egui::Shape::line(vec![d(-3.6, 0.2), d(-1.2, 2.7), d(3.7, -2.6)], net));
            }
            CheckState::Warn | CheckState::Unknown => {
                p.line_segment([d(0.0, -4.0), d(0.0, 1.0)], net);
                p.circle_filled(d(0.0, 3.6), 1.0, Color32::WHITE);
            }
            CheckState::Fail => {
                p.line_segment([d(-3.0, -3.0), d(3.0, 3.0)], net);
                p.line_segment([d(-3.0, 3.0), d(3.0, -3.0)], net);
            }
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(tieu_de).font(font(13.0, false)).color(kieu::chu()));
            if !chi_tiet.is_empty() {
                ui.add(egui::Label::new(RichText::new(chi_tiet).font(font(11.5, false)).color(kieu::CHU_PHU)).wrap());
            }
        });
    });
}

fn thu_hoi_chu(s: &SignatureReport) -> (CheckState, String) {
    let nguon = if s.revocation_embedded { " (dữ liệu nhúng trong file)" } else { "" };
    let ngay = s.revoked_at.as_deref().map(|d| format!(" ({d})")).unwrap_or_default();
    match s.revocation {
        RevocationStatus::NotChecked => (CheckState::Unknown, "Chưa kiểm tra thu hồi (không bắt buộc, không phải lỗi).".into()),
        RevocationStatus::Good => (CheckState::Ok, format!("Chứng thư chưa bị thu hồi{nguon}.")),
        RevocationStatus::RevokedAfterSigning => (CheckState::Warn, format!("Bị thu hồi sau thời điểm ký{ngay}: chữ ký vẫn hợp lệ.")),
        RevocationStatus::Revoked => (CheckState::Fail, format!("Chứng thư đã bị thu hồi{ngay}.")),
        RevocationStatus::Unknown => (CheckState::Warn, "Chưa kiểm tra được thu hồi (không tải được danh sách thu hồi); không phải lỗi.".into()),
    }
}

/// Giây (không tính múi giờ) của chuỗi `dd/MM/yyyy HH:mm:ss`, chỉ để tính khoảng cách giữa hai thời điểm cùng múi.
fn giay_tu_chu(t: &str) -> Option<i64> {
    let (ngay, gio) = t.trim().split_once(' ')?;
    let so = |p: &str| p.parse::<i64>().ok();
    let mut d = ngay.split('/');
    let (ng, th, nam) = (so(d.next()?)?, so(d.next()?)?, so(d.next()?)?);
    let mut g = gio.split(':');
    let (h, m, sc) = (so(g.next()?)?, so(g.next()?)?, g.next().and_then(so).unwrap_or(0));
    // Số ngày tính từ lịch dân dụng (thuật toán days_from_civil)
    let (y, mth) = if th <= 2 { (nam - 1, th + 9) } else { (nam, th - 3) };
    let ky = y.div_euclid(400);
    let nam_ky = y - ky * 400;
    let ngay_nam = (153 * mth + 2) / 5 + ng - 1;
    let ngay_ky = nam_ky * 365 + nam_ky / 4 - nam_ky / 100 + ngay_nam;
    Some((ky * 146_097 + ngay_ky) * 86_400 + h * 3600 + m * 60 + sc)
}

/// Thời điểm ký để so giữa các chữ ký: giây của dấu thời gian, không có thì đọc từ giờ hiển thị.
fn thoi_diem_ky(s: &SignatureReport) -> Option<i64> {
    // Giờ hiển thị là giờ Việt Nam; dấu thời gian là giây Unix (UTC) nên cộng 7 giờ cho cùng thang
    s.trusted_unix.map(|u| u + 7 * 3600).or_else(|| s.display_time.as_deref().and_then(giay_tu_chu))
}

/// "2 ngày 3 giờ", "5 giờ 34 phút", "35 phút", "12 giây".
pub(crate) fn cach_nhau(giay: i64) -> String {
    let g = giay.max(0);
    let (ngay, h, m) = (g / 86_400, g % 86_400 / 3600, g % 3600 / 60);
    if ngay > 0 {
        format!("{ngay} ngày {h} giờ")
    } else if h > 0 {
        format!("{h} giờ {m} phút")
    } else if m > 0 {
        format!("{m} phút")
    } else {
        format!("{} giây", g % 60)
    }
}

/// Giờ kiểu PDF `D:YYYYMMDDHHmmSS+07'00'` thành `dd/MM/yyyy HH:mm:ss (+07:00)`; chuỗi lạ thì để nguyên.
pub(crate) fn gio_pdf_de_doc(t: &str) -> String {
    let so = t.trim().trim_start_matches("D:");
    let (ngay, mui) = so.split_at(so.find(['+', '-', 'Z']).unwrap_or(so.len()));
    if ngay.len() < 14 || !ngay.is_char_boundary(14) || !ngay[..14].bytes().all(|b| b.is_ascii_digit()) {
        return t.to_owned();
    }
    let mui: String = mui.chars().filter(|c| *c != '\'').collect();
    let mui = match mui.as_str() {
        "" => String::new(),
        "Z" => " (UTC)".to_owned(),
        m if m.len() >= 5 => format!(" ({}:{})", &m[..3], &m[3..5]),
        m => format!(" ({m})"),
    };
    format!("{}/{}/{} {}:{}:{}{mui}", &ngay[6..8], &ngay[4..6], &ngay[..4], &ngay[8..10], &ngay[10..12], &ngay[12..14])
}

fn ten_nguoi_ky(s: &SignatureReport) -> String {
    match s.kind {
        SignatureKind::DocTimestamp => "Dấu thời gian tài liệu".to_owned(),
        SignatureKind::Signature => s.signed_by.clone().unwrap_or_else(|| "(không rõ người ký)".into()),
    }
}

fn nguon_gio(s: &SignatureReport) -> String {
    match (&s.timestamp_authority, s.has_timestamp) {
        (Some(t), true) => format!("Dấu thời gian · {t}"),
        (None, true) => "Dấu thời gian".to_owned(),
        _ => "Giờ tự khai (không chứng minh được)".to_owned(),
    }
}

/// (nền, viền, chữ) của nhãn kết luận theo nhóm, đúng mã màu của prototype.
fn mau_nhan(g: NhomKq) -> (Color32, Color32, Color32) {
    let m = Color32::from_rgb;
    match g {
        NhomKq::HopLe => (m(0xF3, 0xFA, 0xF2), m(0xBD, 0xE5, 0xB8), m(0x1E, 0x4F, 0x18)),
        NhomKq::KhongHopLe => (m(0xFA, 0xEA, 0xE8), m(0xF0, 0xB4, 0xAE), m(0x7D, 0x10, 0x07)),
        NhomKq::ChuaXacDinh => (m(0xFD, 0xF7, 0xE7), m(0xF4, 0xDC, 0x9A), m(0x79, 0x56, 0x00)),
        NhomKq::KhongCoChuKy => (m(0xF5, 0xF5, 0xF5), m(0xD2, 0xD2, 0xD2), m(0x4D, 0x4D, 0x4D)),
    }
}

/// Nhãn kết luận dạng viên cao 22: nền nhạt, viền và chữ theo nhóm.
fn nhan_vien(ui: &mut egui::Ui, chu: &str, g: NhomKq) {
    let (nen, vien, mau) = mau_nhan(g);
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(kieu::goc(11, 3)).inner_margin(egui::Margin::symmetric(10, 2)).show(ui, |ui| {
        ui.label(RichText::new(chu).font(font(12.5, false)).color(mau));
    });
}

/// Hàng nút viên tổng hợp các chữ ký của file theo kết luận; bấm để lọc (bấm lại "Tất cả" để bỏ lọc).
fn hang_tong_hop(ui: &mut egui::Ui, ds: &[SignatureReport], loc: &mut Option<NhomKq>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
        let dem = |g: NhomKq| ds.iter().filter(|s| nhom_cua(s.verdict) == g).count();
        for (g, ten, so) in [(None, "Tất cả", ds.len()), (Some(NhomKq::HopLe), "Hợp lệ", dem(NhomKq::HopLe)), (Some(NhomKq::KhongHopLe), "Không hợp lệ", dem(NhomKq::KhongHopLe)), (Some(NhomKq::ChuaXacDinh), "Chưa xác định", dem(NhomKq::ChuaXacDinh))] {
            let (chon, bat) = (*loc == g, so > 0);
            let g_ten = ui.painter().layout_no_wrap(ten.to_owned(), font(13.5, false), kieu::chu());
            let g_so = ui.painter().layout_no_wrap(so.to_string(), font(13.5, false), kieu::chu());
            let cham = if g.is_some() { 15.0 } else { 0.0 };
            let (r, ph) = ui.allocate_exact_size(egui::vec2(12.0 + cham + g_ten.size().x + 12.0 + g_so.size().x + 12.0, chu_de::khung(30.0)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, chon, format!("Chữ ký trong file: {ten} {so}")));
            let mo = if bat { 1.0 } else { 0.45 };
            ui.painter().rect(r, if kieu::co_dien() { 3.0 } else { r.height() / 2.0 }, if chon { kieu::nen_chon() } else { Color32::WHITE }, Stroke::new(1.0, if chon { kieu::nhan() } else if ph.hovered() { kieu::CHU_VUA } else { kieu::vien_o() }.gamma_multiply(mo)), StrokeKind::Inside);
            let mut x = r.left() + 12.0;
            if let Some(g) = g {
                ui.painter().circle_filled(egui::pos2(x + 4.0, r.center().y), 4.0, mau_nhom(g).gamma_multiply(mo));
                x += cham;
            }
            ui.painter().galley(egui::pos2(x, r.center().y - g_ten.size().y / 2.0), g_ten.clone(), kieu::chu().gamma_multiply(mo));
            ui.painter().galley(egui::pos2(r.right() - 12.0 - g_so.size().x, r.center().y - g_so.size().y / 2.0), g_so, kieu::chu().gamma_multiply(mo));
            if bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *loc = g;
            }
        }
    });
}

/// Trình tự ký từ trên xuống như các bước của một quy trình: mỗi chữ ký một ô (số thứ tự theo màu kết luận, tên, đơn
/// vị, thời điểm ký, kết luận, trang), giữa hai ô ghi cách nhau bao lâu. Trả chỉ số ô vừa được bấm.
fn trinh_tu_ky(ui: &mut egui::Ui, ds: &[SignatureReport], loc: Option<NhomKq>, chon: usize) -> Option<usize> {
    let mut bam = None;
    let rong = ui.available_width();
    for (i, s) in ds.iter().enumerate() {
        if i > 0 {
            // Vạch dọc + mũi tên xuống, bên cạnh là khoảng cách thời gian với chữ ký trước
            let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(34.0)), Sense::hover());
            let x = r.left() + 28.0;
            ui.painter().vline(x, egui::Rangef::new(r.top() + 3.0, r.bottom() - 9.0), Stroke::new(2.0, kieu::vien_o()));
            ui.painter().add(egui::Shape::convex_polygon(vec![egui::pos2(x - 5.5, r.bottom() - 9.0), egui::pos2(x + 5.5, r.bottom() - 9.0), egui::pos2(x, r.bottom() - 2.0)], kieu::vien_o(), Stroke::NONE));
            if let (Some(a), Some(b)) = (thoi_diem_ky(&ds[i - 1]), thoi_diem_ky(s)) {
                ui.painter().text(egui::pos2(x + 26.0, r.center().y - 2.0), egui::Align2::LEFT_CENTER, format!("sau {}", cach_nhau(b - a)), font(12.5, false), kieu::chu());
            }
        }
        let g = nhom_cua(s.verdict);
        let mau = mau_nhom(g);
        let mo = if loc.is_some_and(|l| l != g) { 0.35 } else { 1.0 };
        let ten = ten_nguoi_ky(s);
        let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(104.0)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chon, format!("Chữ ký {}: {ten}", i + 1)));
        let dang = i == chon;
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect(r, f32::from(kieu::goc(12, 3)), if dang { if kieu::co_dien() { kieu::CD_CHON } else { Color32::from_rgb(0xF5, 0xFA, 0xFF) } } else { Color32::WHITE }, Stroke::new(if dang { 2.0 } else { 1.0 }, if dang { kieu::nhan() } else if ph.hovered() { kieu::CHU_MO } else { kieu::vien_o() }), StrokeKind::Inside);
        let tam = egui::pos2(r.left() + 28.0, r.top() + chu_de::khung(26.0));
        if kieu::co_dien() {
            p.rect_filled(Rect::from_center_size(tam, egui::vec2(28.0, 28.0)), 3.0, mau.gamma_multiply(mo));
        } else {
            p.circle_filled(tam, 14.0, mau.gamma_multiply(mo));
        }
        p.text(tam, egui::Align2::CENTER_CENTER, (i + 1).to_string(), font(13.0, true), Color32::WHITE);
        let x = r.left() + 54.0;
        let rong_chu = (r.right() - 14.0 - x).max(20.0);
        let dong = |y: f32, chu: &str, f: egui::FontId, m: Color32| {
            let gl = crate::app::trang_chu::cat(&p, chu, f, m.gamma_multiply(mo), rong_chu, false);
            p.galley(egui::pos2(x, r.top() + y - gl.size().y / 2.0), gl, Color32::PLACEHOLDER);
        };
        dong(chu_de::khung(22.0), &ten, font(15.0, false), kieu::chu());
        dong(chu_de::khung(41.0), s.organization.as_deref().unwrap_or(""), font(12.5, false), kieu::CHU_PHU);
        dong(chu_de::khung(63.0), s.display_time.as_deref().unwrap_or("Không rõ thời điểm ký"), font(13.5, false), kieu::chu());
        // Nhãn kết luận dạng viên + trang ở mép phải
        let (nen_nhan, vien_nhan, chu_nhan) = mau_nhan(g);
        let gl = p.layout_no_wrap(s.verdict.label().to_owned(), font(12.0, false), chu_nhan.gamma_multiply(mo));
        let o_nhan = Rect::from_min_size(egui::pos2(x, r.top() + chu_de::khung(77.0)), egui::vec2((gl.size().x + 20.0).min(rong_chu - 56.0), chu_de::khung(20.0)));
        p.rect(o_nhan, if kieu::co_dien() { 3.0 } else { o_nhan.height() / 2.0 }, nen_nhan, Stroke::new(1.0, vien_nhan.gamma_multiply(mo)), StrokeKind::Inside);
        p.with_clip_rect(o_nhan.shrink2(egui::vec2(8.0, 0.0))).galley(egui::pos2(o_nhan.left() + 10.0, o_nhan.center().y - gl.size().y / 2.0), gl, Color32::PLACEHOLDER);
        let mut mep_phai = r.right() - 14.0;
        if let Some(t) = s.page {
            let o_trang = p.text(egui::pos2(mep_phai, o_nhan.center().y), egui::Align2::RIGHT_CENTER, format!("Trang {t}"), font(12.5, false), kieu::CHU_PHU.gamma_multiply(mo));
            mep_phai = o_trang.left() - 8.0;
        }
        // Nguồn thời gian đứng cùng dòng, ngay sau nhãn kết luận; thiếu chỗ thì cắt đuôi bằng "…" (rê chuột hiện đủ)
        let nguon = if s.has_timestamp { "Có dấu thời gian" } else { "Giờ tự khai" };
        let x_nguon = o_nhan.right() + 8.0;
        let rong_nguon = mep_phai - x_nguon;
        if rong_nguon > 14.0 {
            let gl = crate::app::trang_chu::cat(&p, nguon, font(12.0, false), if s.has_timestamp { kieu::CHU_PHU } else { kieu::CAM_CHU }.gamma_multiply(mo), rong_nguon, false);
            let o_nguon = Rect::from_min_size(egui::pos2(x_nguon, o_nhan.center().y - gl.size().y / 2.0), gl.size());
            p.galley(o_nguon.min, gl, Color32::PLACEHOLDER);
            ui.interact(o_nguon, ui.scope_id().with(("ks_kt_nguon_gio", i)), Sense::hover()).on_hover_text(nguon_gio(s));
        }
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            bam = Some(i);
        }
    }
    bam
}

/// Lưới `so_cot` cột "nhãn nhỏ ở trên, giá trị ở dưới"; mục không có giá trị thì bỏ.
fn luoi_thong_tin(ui: &mut egui::Ui, so_cot: usize, muc: &[(&str, Option<String>)]) {
    let co: Vec<(&str, &str)> = muc.iter().filter_map(|(k, v)| Some((*k, v.as_deref().filter(|x| !x.trim().is_empty())?))).collect();
    for hang in co.chunks(so_cot) {
        ui.columns(so_cot, |cot| {
            for (c, (k, v)) in cot.iter_mut().zip(hang) {
                c.spacing_mut().item_spacing.y = 1.0;
                c.label(RichText::new(*k).font(font(12.0, false)).color(kieu::CHU_PHU));
                c.add(egui::Label::new(RichText::new(*v).font(font(13.0, false)).color(kieu::chu())).wrap());
            }
        });
        ui.add_space(5.0);
    }
}

/// Tiêu đề một mục trong thẻ chi tiết, có vạch kẻ chạy tới mép phải.
fn tieu_de_muc(ui: &mut egui::Ui, chu: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(chu).font(font(14.0, true)).color(kieu::chu()));
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(16.0)), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, kieu::vien_khung()));
    });
    ui.add_space(4.0);
}

/// Thẻ chi tiết đầy đủ của một chữ ký: đầu thẻ (tên, đơn vị, kết luận), bên dưới chia 2 : 1 giữa thông tin và trang
/// thu nhỏ có khung chữ ký. Trả `true` khi trang thu nhỏ được bấm.
fn the_chu_ky(ui: &mut egui::Ui, i: usize, n: usize, s: &SignatureReport, anh: Option<&(egui::TextureHandle, (f64, f64))>, tong_trang: usize) -> bool {
    let mut bam_trang = false;
    let g = nhom_cua(s.verdict);
    let mau = mau_nhom(g);
    let ten = ten_nguoi_ky(s);
    egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, if g == NhomKq::KhongHopLe { kieu::DO_VIEN } else { kieu::vien_o() })).corner_radius(kieu::goc(12, 0)).inner_margin(egui::Margin::symmetric(18, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 3.0;
        // Đầu thẻ: vòng tròn chữ cái đầu theo màu kết luận, tên to, đơn vị; bên phải nhãn kết luận và thứ tự · trang
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(38.0), chu_de::khung(38.0)), Sense::hover());
            if kieu::co_dien() {
                ui.painter().rect_filled(o, 3.0, mau);
            } else {
                ui.painter().circle_filled(o.center(), o.width() / 2.0, mau);
            }
            let tat: String = ten.split_whitespace().rev().take(2).collect::<Vec<_>>().into_iter().rev().filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
            ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, tat, font(14.0, false), Color32::WHITE);
            // Khối phải có bề rộng cố định (nhãn kết luận + thứ tự · trang); phần còn lại cho tên và đơn vị
            let trang = s.page.map_or(String::new(), |t| format!(" · trang {t}"));
            let thu_tu = format!("Chữ ký {}/{n}{trang}", i + 1);
            let rong_phai = (ui.painter().layout_no_wrap(thu_tu.clone(), font(12.5, false), kieu::CHU_PHU).size().x.max(ui.painter().layout_no_wrap(s.verdict.label().to_owned(), font(12.5, false), mau).size().x + 22.0) + 4.0).min(ui.available_width() * 0.45);
            let rong_ten = (ui.available_width() - rong_phai - 12.0).max(60.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_ten, chu_de::khung(38.0)), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(rong_ten);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(RichText::new(&ten).font(font(18.0, false)).color(kieu::chu())).truncate());
                if let Some(dv) = s.organization.as_deref().filter(|x| !x.is_empty()) {
                    ui.add(egui::Label::new(RichText::new(dv).font(font(13.0, false)).color(kieu::CHU_PHU)).wrap());
                }
            });
            ui.allocate_ui_with_layout(egui::vec2(rong_phai, chu_de::khung(38.0)), egui::Layout::top_down(egui::Align::Max), |ui| {
                ui.set_width(rong_phai);
                ui.spacing_mut().item_spacing.y = 5.0;
                nhan_vien(ui, s.verdict.label(), g);
                ui.label(RichText::new(thu_tu).font(font(12.5, false)).color(kieu::CHU_PHU));
            });
        });
        // Dưới đầu thẻ chia 2 : 1: trái là dải thời điểm ký | kết luận và ba mục thông tin, phải là trang thu nhỏ có
        // khung chữ ký tô nền. Chữ ký không hiện trên trang thì thông tin chiếm hết bề ngang.
        ui.add_space(6.0);
        match s.page.filter(|_| s.visible && s.placement.is_some()) {
            Some(trang) => {
                let rong = ui.available_width();
                let rong_phai = ((rong - 16.0) / 3.0).floor();
                let rong_trai = rong - 16.0 - rong_phai;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    ui.allocate_ui_with_layout(egui::vec2(rong_trai, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(rong_trai);
                        than_chu_ky(ui, s, 2);
                    });
                    ui.allocate_ui_with_layout(egui::vec2(rong_phai, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(rong_phai);
                        bam_trang = trang_thu_nho(ui, s, anh, trang, tong_trang);
                    });
                });
            }
            None => than_chu_ky(ui, s, 3),
        }
    });
    bam_trang
}

/// Trang thu nhỏ có chữ ký: cả trang, khung chữ ký viền và tô nền theo màu kết luận (như khung đang chọn ở vùng xem
/// của tab Ký số). Trả `true` khi được bấm (màn chuyển sang tab Ký số, tới trang đó và chọn chữ ký này).
fn trang_thu_nho(ui: &mut egui::Ui, s: &SignatureReport, anh: Option<&(egui::TextureHandle, (f64, f64))>, trang: u32, tong_trang: usize) -> bool {
    let rong = ui.available_width();
    let ti_le = anh.map_or(297.0 / 210.0, |(_, k)| (k.1 / k.0.max(1.0)) as f32);
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, rong * ti_le), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xem chữ ký ở tab Ký số"));
    let p = ui.painter();
    p.rect_filled(o.translate(egui::vec2(0.0, 1.5)).expand(1.0), 0.0, Color32::from_black_alpha(28));
    p.rect_filled(o, 0.0, Color32::WHITE);
    match anh {
        Some((t, _)) => {
            p.image(t.id(), o, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            p.text(o.center(), egui::Align2::CENTER_CENTER, "Đang tải trang…", font(12.5, false), kieu::CHU_PHU);
        }
    }
    p.rect_stroke(o, 0.0, Stroke::new(1.0, if ph.hovered() { kieu::nhan() } else { kieu::vien_o() }), StrokeKind::Outside);
    if let Some(k) = &s.placement {
        let mau = mau_nhom(nhom_cua(s.verdict));
        let khung = Rect::from_min_size(o.min + egui::vec2(o.width() * k.x_ratio as f32, o.height() * k.y_ratio as f32), egui::vec2(o.width() * k.width_ratio as f32, o.height() * k.height_ratio as f32));
        p.rect(khung, 0.0, mau.gamma_multiply(0.22), Stroke::new(2.0, mau), StrokeKind::Outside);
    }
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(RichText::new(format!("Trang {trang}/{tong_trang} · bấm để xem ở tab Ký số")).font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
    });
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Thân thẻ chi tiết: dải thời điểm ký | kết luận, các cảnh báo, rồi ba mục thông tin (lưới `so_cot` cột).
fn than_chu_ky(ui: &mut egui::Ui, s: &SignatureReport, so_cot: usize) {
    let g = nhom_cua(s.verdict);
    let (thu_hoi_tt, thu_hoi) = thu_hoi_chu(s);
    let dat = s.checks.iter().filter(|c| c.state == CheckState::Ok).count() + usize::from(thu_hoi_tt == CheckState::Ok);
    ui.spacing_mut().item_spacing.y = 3.0;
    // Dải nổi: thời điểm ký | kết luận (hai ô thẳng hàng với hai cột thông tin bên dưới)
    egui::Frame::new().fill(if kieu::co_dien() { kieu::CD_NEN_CAO } else { Color32::from_rgb(0xFA, 0xFA, 0xFA) }).stroke(Stroke::new(1.0, kieu::vien_khung())).corner_radius(kieu::goc(8, 0)).inner_margin(egui::Margin::symmetric(16, 7)).show(ui, |ui| {
        ui.columns(2, |cot| {
            for c in cot.iter_mut() {
                c.spacing_mut().item_spacing.y = 2.0;
            }
            cot[0].label(RichText::new("Thời điểm ký").font(font(12.5, false)).color(kieu::CHU_PHU));
            cot[0].label(RichText::new(s.display_time.as_deref().unwrap_or("Không rõ")).font(font(16.0, false)).color(kieu::chu()));
            cot[0].add(egui::Label::new(RichText::new(nguon_gio(s)).font(font(12.5, false)).color(if s.has_timestamp { kieu::CHU_PHU } else { kieu::CAM_CHU })).wrap());
            cot[1].label(RichText::new("Kết luận").font(font(12.5, false)).color(kieu::CHU_PHU));
            cot[1].add(egui::Label::new(RichText::new(s.verdict.label()).font(font(16.0, false)).color(mau_nhan(g).2)).wrap());
            cot[1].label(RichText::new(format!("Đạt {dat}/{} mục kiểm", s.checks.len() + 1)).font(font(12.5, false)).color(kieu::CHU_PHU));
        });
    });
    if let Some(r) = &s.reason {
        ui.add_space(8.0);
        kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[(r.as_str(), false)], kieu::DO_DAM));
    }
    for w in &s.warnings {
        ui.add_space(6.0);
        kieu::hop_bao(ui, "khien_hoi", kieu::VANG_NEN, kieu::VANG_VIEN, kieu::CAM, kieu::doan(&[(w.as_str(), false)], kieu::CAM_CHU));
    }
    let co = |v: &Option<String>| v.clone().filter(|x| !x.trim().is_empty());
    tieu_de_muc(ui, "Người ký và chứng thư");
    luoi_thong_tin(
        ui,
        so_cot,
        &[
            ("Đơn vị cấp chứng thư", co(&s.issuer)),
            ("Số serial chứng thư", co(&s.signer_serial)),
            ("Hiệu lực chứng thư", s.cert_valid_from.as_ref().zip(s.cert_valid_to.as_ref()).map(|(a, b)| format!("{a} – {b}"))),
            ("CA gốc", Some(s.signer_root.clone().unwrap_or_else(|| "Không thuộc CA tin cậy (Ban Cơ yếu / Root CA quốc gia)".into()))),
        ],
    );
    tieu_de_muc(ui, "Chữ ký");
    luoi_thong_tin(
        ui,
        so_cot,
        &[
            ("Máy chủ dấu thời gian", Some(co(&s.timestamp_authority).unwrap_or_else(|| "Không có".into()))),
            ("Giờ khai trong chữ ký", co(&s.signing_time).or_else(|| co(&s.pdf_time).map(|t| gio_pdf_de_doc(&t)))),
            ("Vị trí trên văn bản", Some(match (s.page, s.visible) {
                (Some(t), true) => format!("Trang {t} · có hình chữ ký"),
                (Some(t), false) => format!("Trang {t} · không hiện hình"),
                (None, _) => "Không hiện trên trang".to_owned(),
            })),
            ("Lý do ký", co(&s.sign_reason)),
            ("Nơi ký", co(&s.location)),
            ("Phạm vi bản", Some(if s.covers_whole_file { "Phủ toàn bộ file" } else { "File có bản cập nhật sau chữ ký này" }.to_owned())),
            ("Kiểu PAdES", Some(s.sub_filter.clone())),
            ("Thuật toán băm", co(&s.digest_algorithm)),
            ("Lưu trữ dài hạn", Some(if s.long_term { "Có dữ liệu kiểm tra nhúng kèm" } else { "Không nhúng dữ liệu kiểm tra" }.to_owned())),
        ],
    );
    tieu_de_muc(ui, "Kết quả kiểm tra");
    let mut muc: Vec<(CheckState, String, String)> = s.checks.iter().map(|c| (c.state, c.label.to_owned(), c.detail.clone())).collect();
    muc.push((thu_hoi_tt, "Thu hồi chứng thư".to_owned(), thu_hoi));
    if let Some(r) = &s.signer_root {
        muc.push((CheckState::Ok, "Chuỗi chứng thực".to_owned(), format!("Đến {r}")));
    }
    for hang in muc.chunks(2) {
        ui.columns(2, |cot| {
            for (c, (tt, nhan, chi_tiet)) in cot.iter_mut().zip(hang) {
                dong_kiem(c, *tt, nhan, chi_tiet);
            }
        });
        ui.add_space(3.0);
    }
}

impl ManKySo {
    /// Việc nền của tab Kiểm tra chữ ký: bắt đầu kiểm khi vừa vào tab, nhận kết quả.
    pub(super) fn kt_chuan_bi(&mut self, ctx: &egui::Context) {
        if self.kt.muc_tieu.is_none() && !self.kt.dang_chay() {
            if let Some(p) = self.duong_dan_mo().map(Path::to_owned) {
                self.kt.bat_dau(p, ctx);
            }
        }
        self.kt.nhan_tin();
        self.nhan_bao_cao(ctx);
        if self.kt.dang_chay() || self.kt.hop_luu.is_some() || self.kt.ghi.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }

    /// Tấm phải của tab Kiểm tra chữ ký: chi tiết file đang chọn, thanh dưới. Danh sách nằm ở cột trái của màn.
    pub(super) fn ve_kt_phai(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut viec: Option<Viec> = None;
        egui::Panel::bottom("ks_kt_duoi").exact_size(kieu::cao_duoi()).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin { left: 16, right: 16, top: 1, bottom: 0 })).show(ui, |ui| {
            let o = ui.max_rect().expand2(egui::vec2(16.0, 0.0));
            ui.painter().hline(o.x_range(), o.top() - 0.5, Stroke::new(1.0, kieu::vien_khung()));
            viec = self.thanh_duoi_kt(ui);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(20, 16))).show(ui, |ui| {
            self.chi_tiet_kt(ui);
        });
        match viec {
            Some(Viec::KiemLai(p)) => self.kt.bat_dau(p, &ctx),
            Some(Viec::Dung) => self.kt.dung_lai(),
            None => {}
        }
    }

    fn thanh_duoi_kt(&mut self, ui: &mut egui::Ui) -> Option<Viec> {
        let mut viec = None;
        let dang = self.kt.dang_chay();
        let ket_qua_ra = self.chay.thu_muc_ra().filter(|p| p.is_dir() && self.kt.muc_tieu.as_deref() != Some(p.as_path()));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.add_enabled_ui(!dang, |ui| {
                let mut b = self.kt.thu_hoi;
                if kieu::tick_chu(ui, &mut b, "Kiểm tra thu hồi (cần mạng)").clicked() {
                    self.kt.thu_hoi = b;
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dang {
                    if kieu::nut(ui, None, "Dừng", KieuNut::Do, true).clicked() {
                        viec = Some(Viec::Dung);
                    }
                } else if let Some(p) = self.kt.muc_tieu.clone() {
                    if kieu::nut(ui, Some("lam_moi"), "Kiểm tra lại", KieuNut::Thuong, true).clicked() {
                        viec = Some(Viec::KiemLai(p));
                    }
                }
                if let Some(p) = ket_qua_ra {
                    if !dang && kieu::nut(ui, Some("thu_muc"), "Kiểm tra thư mục kết quả", KieuNut::Thuong, true).clicked() {
                        viec = Some(Viec::KiemLai(p));
                    }
                }
            });
        });
        viec
    }

    /// Chi tiết kiểm tra của file đang chọn ở danh sách bên trái (danh sách và bộ lọc dùng chung với tab Ký số).
    fn chi_tiet_kt(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.kt.loi {
            kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Không kiểm tra được: ", true), (e.as_str(), false)], kieu::DO_DAM));
            return;
        }
        if self.kt.muc_tieu.is_none() {
            ui.label(RichText::new("Mở một thư mục hoặc file PDF để kiểm tra chữ ký.").font(font(13.5, false)).color(kieu::CHU_PHU));
            return;
        }
        if self.kt.ds.is_empty() {
            let chu = if self.kt.dang_chay() { "Đang liệt kê file PDF…" } else { "Không có file PDF nào để kiểm tra." };
            ui.label(RichText::new(chu).font(font(13.5, false)).color(kieu::CHU_PHU));
            return;
        }
        let Some(dang_xem) = self.chay.xem.and_then(|i| self.ds.get(i)).map(|m| m.f.duong_dan.clone()) else {
            ui.label(RichText::new("Chọn một file ở danh sách để xem kết quả kiểm tra.").font(font(13.5, false)).color(kieu::CHU_PHU));
            return;
        };
        let Some(m) = self.kt.ds.iter().find(|m| m.duong == dang_xem) else {
            ui.label(RichText::new("File này không nằm trong lần kiểm tra vừa chạy. Bấm Kiểm tra lại.").font(font(13.5, false)).color(kieu::CHU_PHU));
            return;
        };
        // Chữ ký đang xem chi tiết: mặc định là chữ ký cuối (mới nhất) của file
        let tong_trang = self.chay.xem.and_then(|i| self.ds.get(i)).map_or(0, |m| m.f.so_trang);
        let mut sang_ky: Option<(usize, Option<u32>)> = None;
        let mut loc = self.kt.loc_ck;
        let mut buoc = self.kt.buoc.as_ref().filter(|(f, _)| *f == dang_xem).map_or(usize::MAX, |(_, b)| *b);
        if self.kt.buoc.as_ref().is_none_or(|(f, _)| *f != dang_xem) {
            loc = None;
        }
        egui::ScrollArea::vertical().id_salt("ks_kt_chi_tiet").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&m.ten).font(font(14.0, false)).color(kieu::chu()));
                if let Some(k) = &m.kq {
                    let g = nhom_file(k);
                    nhan_vien(ui, k.as_ref().map_or(g.ten(), |r| r.verdict.label()), g);
                }
            });
            match &m.kq {
                None => {
                    ui.label(RichText::new("Đang kiểm tra…").font(font(13.5, false)).color(kieu::CHU_PHU));
                }
                Some(Err(e)) => kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Không đọc được file: ", true), (e.as_str(), false)], kieu::DO_DAM)),
                Some(Ok(r)) => {
                    ui.label(RichText::new(format!("{} chữ ký · kiểm lúc {}{}", r.signatures.len(), self.kt.thoi_diem, if r.revocation_checked { " · đã kiểm thu hồi" } else { "" })).font(font(12.0, false)).color(kieu::CHU_PHU));
                    if r.signatures.is_empty() {
                        kieu::hop_bao(ui, "khien_dung", kieu::NEN_NUT, kieu::vien_khung(), kieu::CHU_PHU, kieu::doan(&[("Không có chữ ký. ", true), ("Văn bản này chưa có chữ ký số nào.", false)], kieu::chu()));
                    }
                    let n = r.signatures.len();
                    if n > 0 {
                        // Tổng hợp kiêm bộ lọc → trình tự ký từ trên xuống (trái) → chi tiết chữ ký đang chọn (phải)
                        ui.add_space(2.0);
                        hang_tong_hop(ui, &r.signatures, &mut loc);
                        if let Some(l) = loc.filter(|l| !r.signatures.get(buoc).is_some_and(|s| nhom_cua(s.verdict) == *l)) {
                            buoc = r.signatures.iter().position(|s| nhom_cua(s.verdict) == l).unwrap_or(buoc);
                        }
                        buoc = buoc.min(n - 1);
                        ui.add_space(6.0);
                        let rong = ui.available_width();
                        let rong_trai = (rong * 0.34).clamp(240.0, 310.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 20.0;
                            ui.allocate_ui_with_layout(egui::vec2(rong_trai, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.set_width(rong_trai);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                if let Some(b) = trinh_tu_ky(ui, &r.signatures, loc, buoc) {
                                    buoc = b;
                                }
                            });
                            ui.allocate_ui_with_layout(egui::vec2((rong - rong_trai - 20.0).max(200.0), 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                let ck = &r.signatures[buoc];
                                let anh = ck.page.and_then(|t| self.vt.anh_trang_cho(ui.ctx(), &dang_xem, t));
                                if the_chu_ky(ui, buoc, n, ck, anh.as_ref(), tong_trang) {
                                    sang_ky = Some((buoc, ck.page));
                                }
                            });
                        });
                    }
                }
            }
        });
        self.kt.loc_ck = loc;
        if buoc != usize::MAX {
            self.kt.buoc = Some((dang_xem, buoc));
        }
        // Bấm trang thu nhỏ: sang tab Ký số, tới trang có chữ ký và chọn đúng chữ ký đó
        if let Some((c, trang)) = sang_ky {
            self.tab = Tab::Ky;
            self.mo_chu_ky = self.chay.xem.map(|f| (f, c));
            self.vt.den_chu_ky(trang, c);
        }
    }

    /// Ghi báo cáo ra `dich` ở luồng nền (hộp lưu đã chọn xong).
    pub(crate) fn xuat_bao_cao_vao(&mut self, dich: PathBuf, ctx: &egui::Context) {
        let ds: Vec<KetQuaFile> = self.kt.ds.iter().filter_map(|m| m.kq.clone().map(|ket_qua| KetQuaFile { ten: m.ten.clone(), ket_qua })).collect();
        let dau = DauBaoCao {
            thoi_diem: self.kt.thoi_diem.clone(),
            may: crate::giao_dien::chan_trang::lay_thong_tin(ctx).map_or_else(|| "máy này".to_owned(), |t| t.ten_pc),
            phien_ban: format!("Sao Mai {}", env!("CARGO_PKG_VERSION")),
            pham_vi: self.kt.muc_tieu.as_deref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            kiem_thu_hoi: self.kt.thu_hoi,
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ghi_bao_cao(&dich, &dau, &ds).map(|()| dich));
            ctx.request_repaint();
        });
        self.kt.ghi = Some(rx);
    }

    fn nhan_bao_cao(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.kt.hop_luu {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    self.kt.hop_luu = None;
                    self.xuat_bao_cao_vao(p, ctx);
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => self.kt.hop_luu = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.kt.ghi {
            match rx.try_recv() {
                Ok(kq) => {
                    self.kt.ghi = None;
                    match kq {
                        Ok(p) => {
                            self.bao(format!("Đã lưu báo cáo: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                            if self.kt.mo_sau_khi_luu {
                                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
                            }
                        }
                        Err(e) => self.bao(e),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.kt.ghi = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    /// Dòng Gần đây của lần kiểm tra: "Kiểm tra: a hợp lệ · b không hợp lệ".
    pub(crate) fn tinh_trang_kiem_tra(&self) -> Option<crate::giao_dien::gan_day::TinhTrang> {
        if !self.kt.da_kiem {
            return None;
        }
        let (a, b) = (self.kt.dem(NhomKq::HopLe), self.kt.dem(NhomKq::KhongHopLe));
        Some(crate::giao_dien::gan_day::TinhTrang { chu: format!("Kiểm tra: {a} hợp lệ · {b} không hợp lệ"), ..Default::default() })
    }
}

enum Viec {
    KiemLai(PathBuf),
    Dung,
}
