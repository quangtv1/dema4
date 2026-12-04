//! Màn Sinh mục lục hồ sơ (bố cục đã duyệt trong prototype): 2 dòng đầu vào (file biên mục + sheet + dòng tiêu đề;
//! mẫu + Ghép biến), khung tab Mẫu / Kết quả với sidebar kéo được, dòng đáy + nút Sinh mục lục, popup tiến độ / kết quả.
//! Đọc Excel ở luồng nền; kiểm tra dữ liệu chạy lại sau mỗi thay đổi; sinh DOCX ở luồng nền, tính lượt license `muc_luc`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, Stroke};

use crate::giao_dien::widget::{kieu_o_chon, mui_ten_chon};
use crate::chung::cau_hinh::{CauHinhMucLuc, RONG_TRAI_ML};
use crate::giao_dien::chu_de::{CHU, NEN, VIEN, VIEN_NHAT};
use crate::chuc_nang::muc_luc::core::doc_bang::{self, BangDuLieu};
use crate::chuc_nang::muc_luc::core::kiem_tra::{self, KetQuaKiemTra};
use crate::chuc_nang::muc_luc::core::mau::{self, MauDaBien};
use crate::chuc_nang::muc_luc::core::mo_phong::{self, Khoi};
use crate::chuc_nang::muc_luc::core::{khop, sinh, Nguon, RangBuoc};

mod bang_bien;
mod bo_cuc;
mod chay;
mod dau_vao;
mod hop_ghep;
mod hop_rh;
mod kieu_red_hat;
mod trang;

use bang_bien::NhomBien;

/// Khối bên phải 2 dòng đầu vào (Sheet + Dòng tiêu đề / Ghép biến) — 2 dòng thẳng cột nhau.
/// Khối phải 2 dòng đầu vào (Sheet · Dòng tiêu đề · nút xổ / Ghép biến…) — ô đường dẫn và ô mẫu bằng nhau.
const RONG_KHOI_PHAI: f32 = 354.0;
const RONG_NUT_XO: f32 = 28.0;
/// Ô số Dòng tiêu đề (chữ số + cột tăng/giảm bên phải).
const RONG_O_SO: f32 = 72.0;
const RONG_TANG_GIAM: f32 = 16.0;
const RONG_NHAN: f32 = 104.0;
const CAO_TAB: f32 = 32.0;
const CAM: Color32 = Color32::from_rgb(0xB8, 0x5F, 0x00);
const NUT_TAT: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xB8);

/// Đuôi file biên mục nhận được (hộp chọn file và kéo thả).
pub(crate) const DUOI_BIEN_MUC: &[&str] = &["xlsx", "xlsb", "xls", "xlsm", "csv"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Mau,
    KetQua,
}

/// Mẫu đang dùng: "" = chưa chọn, "1".."4" = mẫu nhúng sẵn, còn lại = đường dẫn DOCX riêng.
pub(crate) fn ten_mau(ma: &str) -> String {
    if ma.is_empty() {
        return "— Chọn mẫu mục lục —".into();
    }
    match ma.parse::<usize>() {
        Ok(i) if (1..=mau::MAU_CO_SAN.len()).contains(&i) => mau::MAU_CO_SAN[i - 1].0.to_string(),
        _ => format!("Mẫu riêng: {}", Path::new(ma).file_name().map_or_else(|| ma.to_string(), |s| s.to_string_lossy().into_owned())),
    }
}

/// Chuỗi vừa bề rộng `rong` (cỡ chữ thường): dài thì bỏ bớt đầu, thêm "…" — giữ phần cuối (tên file).
fn rut_gon_trai(ui: &egui::Ui, s: &str, rong: f32) -> String {
    let f = egui::TextStyle::Body.resolve(ui.style());
    let do_rong = |t: &str| ui.fonts_mut(|x| x.layout_no_wrap(t.into(), f.clone(), CHU).size().x);
    if do_rong(s) <= rong {
        return s.to_string();
    }
    // Tìm nhị phân số ký tự đầu phải bỏ
    let ky_tu: Vec<char> = s.chars().collect();
    let cat = |i: usize| format!("…{}", ky_tu[i..].iter().collect::<String>());
    let (mut thap, mut cao) = (1, ky_tu.len());
    while thap < cao {
        let giua = (thap + cao) / 2;
        if do_rong(&cat(giua)) <= rong { cao = giua } else { thap = giua + 1 }
    }
    cat(thap)
}

fn byte_mau(ma: &str) -> Result<Vec<u8>, String> {
    match ma.parse::<usize>() {
        Ok(i) if (1..=mau::MAU_CO_SAN.len()).contains(&i) => Ok(mau::MAU_CO_SAN[i - 1].1.to_vec()),
        _ => std::fs::read(ma).map_err(|e| format!("không đọc được mẫu {ma}: {e}")),
    }
}

/// Số dòng xem nhanh ở bảng xổ dưới dòng 1.
const SO_DONG_XEM: usize = 10;

/// 10 dòng đầu sheet (số dòng vật lý, ô thô); dòng tiêu đề nằm quá dòng 9 → lùi cửa sổ để vẫn thấy nó và dòng sau.
fn dong_dau(ma_tran: &[Vec<String>], dong_tieu_de: usize) -> Vec<(usize, Vec<String>)> {
    let dau = (dong_tieu_de + 2).saturating_sub(SO_DONG_XEM).max(1);
    (dau..dau + SO_DONG_XEM).filter_map(|n| ma_tran.get(n - 1).map(|d| (n, d.clone()))).collect()
}

/// Kết quả đọc file biên mục ở luồng nền: dữ liệu (hoặc lỗi) + các dòng đầu để xem nhanh.
type KetQuaDoc = (Result<DuLieu, String>, Vec<(usize, Vec<String>)>);

pub struct DuLieu {
    /// File đã đọc (ô đường dẫn có thể đang gõ dở file khác).
    pub duong_dan: PathBuf,
    pub bang: Arc<BangDuLieu>,
    pub khac_nhau: Vec<usize>,
    pub ds_sheet: Vec<String>,
    pub sheet: String,
}

pub struct MauDung {
    pub db: Arc<MauDaBien>,
    pub nhom: NhomBien,
    pub trang: Vec<Khoi>,
}

struct DangSinh {
    nhan: Receiver<sinh::SuKien>,
    dung: Arc<AtomicBool>,
    lan: crate::chung::license::LanChay,
    i: usize,
    ten: String,
    bat_dau: Instant,
    tong: usize,
    van_ban: usize,
    thu_muc: PathBuf,
}

struct DaSinh {
    tk: sinh::TongKet,
    tong: usize,
    van_ban: usize,
    thu_muc: PathBuf,
    co_telegram: bool,
}

pub struct ManMucLuc {
    pub license: Arc<crate::chung::license::KiemTra>,
    pub file: String,
    o_dong: String,
    pub mau_chon: String,
    pub du_lieu: Option<DuLieu>,
    /// Đang xổ bảng xem các dòng đầu sheet (kiểm tra chọn đúng Dòng tiêu đề).
    xem_dong: bool,
    /// Các dòng đầu sheet (số dòng vật lý, ô thô) của lần đọc gần nhất — có cả khi Dòng tiêu đề sai.
    dong_dau: Vec<(usize, Vec<String>)>,
    loi_doc: Option<String>,
    doc_nen: Option<Receiver<KetQuaDoc>>,
    chon_file: Option<Receiver<Option<PathBuf>>>,
    /// Ô file biên mục của màn làm việc đang có focus: đang gõ / xoá đường dẫn thì không về màn đầu.
    dang_go: bool,
    chon_mau: Option<Receiver<Option<PathBuf>>>,
    /// Hộp lưu mẫu đang mở (link "Lưu mẫu" ở đuôi ô chọn mẫu) và kết quả lần lưu gần nhất (hiện ở dòng đáy).
    luu_mau: Option<Receiver<Option<PathBuf>>>,
    da_luu_mau: Option<(Result<PathBuf, String>, Instant)>,
    pub mau: Option<MauDung>,
    loi_mau: Option<String>,
    /// Mẫu chọn được nhưng không đúng yêu cầu (vd không có biến): vẫn xem nội dung, kèm dải cảnh báo `loi_mau`.
    trang_mau_loi: Option<Vec<Khoi>>,
    /// Vừa bấm ⓧ bỏ mẫu riêng → màn giới thiệu làm nổi bước 2 (chọn mẫu).
    da_bo_mau: bool,
    /// Ràng buộc đã lưu (mẫu, JSON) — áp lại khi đọc xong dữ liệu.
    bien_luu: (String, String),
    pub rb: RangBuoc,
    pub kq: KetQuaKiemTra,
    canh_bao_hs: Vec<Option<String>>,
    pub tab: Tab,
    pub hs: usize,
    pub mo: Option<String>,
    o_go: String,
    sang: Option<String>,
    zoom: f32,
    trang_kq: Option<(usize, u64, Vec<Khoi>)>,
    phien_rb: u64,
    rong_trai: f32,
    /// Cột trái co lại khi chưa có đủ File biên mục + Mẫu mục lục, tự mở khi đủ (chỉ đổi lúc trạng thái đủ đổi).
    trai_gon: bool,
    du_truoc: Option<bool>,
    sinh: Option<DangSinh>,
    da_sinh: Option<DaSinh>,
    /// Số DOCX lần Sinh gần nhất của file biên mục đang mở (tình trạng Làm tiếp gần đây).
    pub(crate) so_da_sinh: Option<usize>,
    hop_license: Option<crate::giao_dien::hop_license::HopLicense>,
    yeu_cau_sinh: bool,
    /// Ô Kèm PDF: sinh xong ghi thêm PDF cạnh DOCX.
    kem_pdf: bool,
    /// Red Hat: hộp xác nhận trước khi sinh đang mở; hộp "Đang sinh" đã bị ✕ ẩn (việc sinh vẫn chạy, đáy có nút Dừng).
    hop_xn_sinh: bool,
    an_hop_sinh: bool,
    /// Hộp Ghép biến đang mở: ràng buộc lúc mở (Huỷ trả lại); `mo_hop` = biến đang sửa trong hộp.
    hop_ghep: Option<RangBuoc>,
    mo_hop: Option<String>,
    /// Lựa chọn thay đổi → ghi `.sohoa-sm.cfg` (gui.rs ghi).
    pub cfg_doi: bool,
}

impl Default for ManMucLuc {
    fn default() -> Self {
        Self::tu_cau_hinh(&CauHinhMucLuc::default())
    }
}

impl ManMucLuc {
    pub fn tu_cau_hinh(c: &CauHinhMucLuc) -> Self {
        let mut m = ManMucLuc {
            license: crate::chung::license::KiemTra::mac_dinh(),
            file: c.file.clone(),
            o_dong: c.dong_tieu_de.to_string(),
            mau_chon: c.mau.clone(),
            du_lieu: None,
            xem_dong: false,
            dong_dau: Vec::new(),
            loi_doc: None,
            doc_nen: None,
            chon_file: None,
            dang_go: false,
            chon_mau: None,
            luu_mau: None,
            da_luu_mau: None,
            mau: None,
            loi_mau: None,
            trang_mau_loi: None,
            da_bo_mau: false,
            bien_luu: (c.mau.clone(), c.bien.clone()),
            rb: RangBuoc::default(),
            kq: KetQuaKiemTra::default(),
            canh_bao_hs: Vec::new(),
            tab: Tab::Mau,
            hs: 0,
            mo: None,
            o_go: String::new(),
            sang: None,
            zoom: 1.0,
            trang_kq: None,
            phien_rb: 0,
            rong_trai: c.rong_trai,
            trai_gon: false,
            du_truoc: None,
            sinh: None,
            da_sinh: None,
            so_da_sinh: None,
            hop_license: None,
            yeu_cau_sinh: false,
            kem_pdf: c.kem_pdf,
            hop_xn_sinh: false,
            an_hop_sinh: false,
            hop_ghep: None,
            mo_hop: None,
            cfg_doi: false,
        };
        m.nap_mau();
        if !m.file.trim().is_empty() && Path::new(m.file.trim()).is_file() {
            m.doc_du_lieu(None, Some(c.sheet.clone()));
        }
        m
    }

    /// Màn mới như lần đầu mở chức năng: không nạp lại file / sheet / mẫu / dòng tiêu đề cũ; chỉ giữ bề rộng sidebar
    /// và cách ghép biến đã lưu (áp lại khi người dùng chọn đúng mẫu đó).
    pub fn moi(c: &CauHinhMucLuc) -> Self {
        let mut m = Self::tu_cau_hinh(&CauHinhMucLuc { rong_trai: c.rong_trai, ..Default::default() });
        m.bien_luu = (c.mau.clone(), c.bien.clone());
        m
    }

    /// Mở lại chức năng (chuyển từ chức năng khác sang): về trạng thái ban đầu, giữ license + cách ghép đã lưu.
    pub fn dat_lai(&mut self) {
        let mut moi = Self::moi(&CauHinhMucLuc { rong_trai: self.rong_trai, ..Default::default() });
        moi.license = self.license.clone();
        moi.kem_pdf = self.kem_pdf;
        moi.bien_luu = std::mem::take(&mut self.bien_luu);
        *self = moi;
    }

    pub fn dang_chay(&self) -> bool {
        self.sinh.is_some()
    }

    /// Ghi lựa chọn hiện tại vào cấu hình (gọi khi `cfg_doi`).
    pub fn ghi_vao(&self, c: &mut CauHinhMucLuc) {
        c.file = self.file.trim().to_string();
        if let Some(d) = &self.du_lieu {
            c.sheet = d.sheet.clone();
        }
        c.dong_tieu_de = self.dong_tieu_de() as u32;
        c.rong_trai = self.rong_trai;
        c.kem_pdf = self.kem_pdf;
        // `mau` + `bien` = cách ghép biến đã lưu và mẫu nó thuộc về (mở lại app không tự chọn lại mẫu)
        c.mau = self.bien_luu.0.clone();
        c.bien = self.bien_luu.1.clone();
    }

    fn dong_tieu_de(&self) -> usize {
        self.o_dong.trim().parse::<usize>().ok().filter(|n| *n >= 1).unwrap_or(1)
    }

    // ---- Nạp dữ liệu / mẫu, ràng buộc, kiểm tra ----

    fn nap_mau(&mut self) {
        self.mau = None;
        self.loi_mau = None;
        self.trang_mau_loi = None;
        if !self.mau_chon.is_empty() {
            self.da_bo_mau = false;
            match byte_mau(&self.mau_chon) {
                Err(e) => self.loi_mau = Some(e),
                Ok(b) => match mau::bien_dich(&b).and_then(|db| Ok((mo_phong::mo_phong(&b)?, db))) {
                    Ok((trang, db)) => self.mau = Some(MauDung { nhom: NhomBien { nhom: khop::nhom_bien(&db) }, db: Arc::new(db), trang }),
                    // Mẫu sai yêu cầu (vd không có bảng chứa biến): vẫn cho xem nội dung để người dùng biết sửa gì
                    Err(e) => {
                        self.loi_mau = Some(format!("Mẫu không đúng yêu cầu: {e}"));
                        self.trang_mau_loi = mo_phong::mo_phong(&b).ok();
                    }
                },
            }
        }
        self.ap_rang_buoc();
    }

    /// Đọc file ở luồng nền: danh sách sheet, bảng (sheet chọn / sheet đã nhớ / sheet đầu), số giá trị khác nhau.
    /// Dòng Làm tiếp gần đây: file biên mục + sheet + dòng tiêu đề + mẫu; đã sinh bao nhiêu mục lục.
    pub fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        let d = self.du_lieu.as_ref()?;
        let chu = self.so_da_sinh.map_or_else(|| "Chưa sinh".into(), |n| format!("Đã sinh {} mục lục", so(n)));
        let mut m = MucGanDay::moi(ChucNang::MucLuc, d.duong_dan.display().to_string(), TinhTrang { chu, ..Default::default() });
        m.sheet = Some(d.sheet.clone());
        m.dong_tieu_de = Some(self.dong_tieu_de() as u32);
        m.mau = (!self.mau_chon.is_empty()).then(|| self.mau_chon.clone());
        Some(m)
    }

    /// Mở từ Làm tiếp gần đây: file biên mục + sheet + dòng tiêu đề + mẫu (đọc ở luồng nền như khi chọn file).
    /// Chọn file biên mục (nút Chọn / kéo thả): đọc lại bảng, giữ mẫu đang chọn.
    pub(crate) fn chon_file_du_lieu(&mut self, file: String, ctx: &egui::Context) {
        self.file = file;
        self.cfg_doi = true;
        self.doc_du_lieu(Some(ctx), None);
    }

    pub fn mo_tu_gan_day(&mut self, file: &str, sheet: Option<String>, dong: Option<u32>, mau: Option<&str>, ctx: &egui::Context) {
        self.file = file.to_string();
        if let Some(d) = dong {
            self.o_dong = d.to_string();
        }
        self.mau_chon = mau.unwrap_or_default().to_string();
        self.nap_mau();
        self.cfg_doi = true;
        self.doc_du_lieu(Some(ctx), sheet);
    }

    pub fn doc_du_lieu(&mut self, ctx: Option<&egui::Context>, sheet: Option<String>) {
        self.so_da_sinh = None;
        let p = PathBuf::from(self.file.trim());
        let dong = self.dong_tieu_de();
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.cloned();
        std::thread::spawn(move || {
            let mut dau = Vec::new();
            let kq = (|| {
                let ds_sheet = doc_bang::danh_sach_sheet(&p)?;
                let sheet = sheet.filter(|s| ds_sheet.contains(s)).or_else(|| ds_sheet.first().cloned()).unwrap_or_default();
                let ma_tran = doc_bang::doc_ma_tran(&p, (!sheet.is_empty()).then_some(sheet.as_str()), dong)?;
                dau = dong_dau(&ma_tran, dong);
                let bang = doc_bang::tu_ma_tran(ma_tran, dong)?;
                Ok(DuLieu { khac_nhau: khop::dem_khac_nhau(&bang), bang: Arc::new(bang), ds_sheet, sheet, duong_dan: p.clone() })
            })();
            let kq = (kq, dau);
            let _ = gui.send(kq);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.doc_nen = Some(nhan);
    }

    /// Ràng buộc khi đổi dữ liệu / mẫu: dùng lại lựa chọn đã lưu cho đúng mẫu này (bỏ cột không còn), không có → tự khớp.
    fn ap_rang_buoc(&mut self) {
        let (Some(m), Some(d)) = (&self.mau, &self.du_lieu) else {
            self.kiem_tra_lai();
            return;
        };
        let tu_khop = khop::tu_khop(&m.db, &d.bang.tieu_de);
        let luu = (self.bien_luu.0 == self.mau_chon).then(|| RangBuoc::doc_json(&self.bien_luu.1)).flatten();
        self.rb = match luu {
            Some(mut rb) => {
                let co_cot = |c: &str| d.bang.cot(c).is_some();
                let tat_ca: Vec<&String> = m.nhom.nhom.iter().flatten().collect();
                rb.bien.retain(|(b, n)| tat_ca.contains(&b) && !matches!(n, Nguon::Cot(c) if !co_cot(c)));
                if !co_cot(&rb.cot_nhom) {
                    rb.cot_nhom = tu_khop.cot_nhom.clone();
                }
                for (b, n) in tu_khop.bien.iter().filter(|(_, n)| *n == Nguon::TuDong) {
                    if rb.nguon(b).is_none() {
                        rb.bien.push((b.clone(), n.clone()));
                    }
                }
                rb
            }
            None => tu_khop,
        };
        self.kiem_tra_lai();
    }

    fn kiem_tra_lai(&mut self) {
        self.phien_rb += 1;
        self.trang_kq = None;
        let (Some(m), Some(d)) = (&self.mau, &self.du_lieu) else {
            self.kq = KetQuaKiemTra::default();
            self.canh_bao_hs.clear();
            return;
        };
        self.kq = kiem_tra::kiem_tra(&m.db, &d.bang, &self.rb);
        // Cảnh báo theo hồ sơ: ô trống ở cột đã ghép (mục lục để trống ô đó)
        self.canh_bao_hs = self
            .kq
            .ho_so
            .iter()
            .map(|h| {
                let mut dau = None;
                let mut so = 0;
                for &r in &h.dong {
                    for (b, n) in &self.rb.bien {
                        let Nguon::Cot(c) = n else { continue };
                        let trong_bang = m.db.bien_dong.contains(b);
                        if (trong_bang || r == h.dong[0]) && d.bang.o(r, c).trim().is_empty() {
                            so += 1;
                            dau.get_or_insert_with(|| format!("dòng {} trống cột {c} — ô để trống trong mục lục", d.bang.so_dong.get(r).copied().unwrap_or(r + 1)));
                        }
                    }
                }
                dau.map(|s| if so > 1 { format!("{s} (+{} ô trống khác)", so - 1) } else { s })
            })
            .collect();
        self.hs = self.hs.min(self.kq.ho_so.len().saturating_sub(1));
    }

    pub fn dat_nguon(&mut self, bien: &str, nguon: Option<Nguon>) {
        self.rb.bien.retain(|(b, _)| b != bien);
        if let Some(n) = nguon {
            self.rb.bien.push((bien.to_string(), n));
        }
        self.mo = None;
        self.da_doi();
    }

    pub fn dat_nhom(&mut self, cot: &str) {
        self.rb.cot_nhom = cot.to_string();
        self.da_doi();
    }

    fn da_doi(&mut self) {
        self.bien_luu = (self.mau_chon.clone(), self.rb.json());
        self.cfg_doi = true;
        self.kiem_tra_lai();
    }

    /// Về "chưa chọn mẫu": ô mẫu trống, trang mẫu / biến / kết quả để trắng.
    fn bo_mau(&mut self) {
        self.mau_chon.clear();
        self.mau = None;
        self.loi_mau = None;
        self.trang_mau_loi = None;
        self.da_bo_mau = true;
        self.mo = None;
        self.sang = None;
        self.tab = Tab::Mau;
        self.cfg_doi = true;
    }

    /// Bỏ file biên mục đang chọn — dữ liệu, kết quả để trắng như lúc chưa chọn đường dẫn; mẫu giữ nguyên
    /// (mẫu chỉ đổi khi người dùng chọn lại).
    fn xoa_file(&mut self) {
        self.file.clear();
        self.du_lieu = None;
        self.loi_doc = None;
        self.doc_nen = None;
        self.xem_dong = false;
        self.dong_dau.clear();
        self.hs = 0;
        self.cfg_doi = true;
        self.ap_rang_buoc();
    }

    /// Màn đầu: chưa có file biên mục đã chốt (file, dữ liệu, đang đọc) và ô file không đang được gõ.
    /// Không dựa vào chữ trong ô, để xoá hết đường dẫn ở màn làm việc không đẩy người dùng về màn đầu.
    pub(crate) fn man_dau(&self) -> bool {
        self.file.trim().is_empty() && !self.dang_go && self.du_lieu.is_none() && self.doc_nen.is_none()
    }

    /// Mở một đường dẫn kéo thả / dán / chọn từ màn đầu: chỉ nhận file biên mục (Excel / CSV). `false` = sai loại.
    pub(crate) fn mo_duong_dan(&mut self, p: PathBuf, ctx: &egui::Context) -> bool {
        let dung = p.is_file() && p.extension().is_some_and(|e| DUOI_BIEN_MUC.iter().any(|d| e.eq_ignore_ascii_case(d)));
        if dung {
            self.chon_file_du_lieu(p.display().to_string(), ctx);
        }
        dung
    }

    fn co_du_lieu(&self) -> bool {
        self.du_lieu.is_some() && self.mau.is_some()
    }

    fn so_van_ban(&self) -> usize {
        self.kq.ho_so.iter().map(|h| h.dong.len()).sum()
    }

    fn co_the_sinh(&self) -> bool {
        self.co_du_lieu() && self.kq.loi.is_empty() && !self.kq.ho_so.is_empty() && self.sinh.is_none()
    }

    // ---- Nhận kết quả luồng nền ----

    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.chon_file {
            match n.try_recv() {
                Ok(p) => {
                    self.chon_file = None;
                    if let Some(p) = p {
                        self.chon_file_du_lieu(p.display().to_string(), ctx);
                    }
                }
                Err(TryRecvError::Disconnected) => self.chon_file = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(n) = &self.chon_mau {
            match n.try_recv() {
                Ok(p) => {
                    self.chon_mau = None;
                    if let Some(p) = p {
                        self.mau_chon = p.display().to_string();
                        self.cfg_doi = true;
                        self.tab = Tab::Mau;
                        self.nap_mau();
                    }
                }
                Err(TryRecvError::Disconnected) => self.chon_mau = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(n) = &self.doc_nen {
            match n.try_recv() {
                Ok((kq, dau)) => {
                    self.doc_nen = None;
                    self.dong_dau = dau;
                    match kq {
                        Ok(d) => {
                            self.du_lieu = Some(d);
                            self.loi_doc = None;
                            self.hs = 0;
                        }
                        Err(e) => {
                            self.du_lieu = None;
                            self.loi_doc = Some(e);
                        }
                    }
                    self.ap_rang_buoc();
                    self.cfg_doi = true;
                }
                Err(TryRecvError::Disconnected) => self.doc_nen = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(n) = &self.luu_mau {
            match n.try_recv() {
                Ok(p) => {
                    self.luu_mau = None;
                    if let Some(p) = p {
                        let kq = byte_mau(&self.mau_chon).and_then(|b| std::fs::write(&p, b).map_err(|e| format!("không ghi được {}: {e}", p.display()))).map(|_| p);
                        self.da_luu_mau = Some((kq, Instant::now()));
                    }
                }
                Err(TryRecvError::Disconnected) => self.luu_mau = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Báo "Đã lưu mẫu" ở dòng đáy 15 giây
        if self.da_luu_mau.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(15)) {
            self.da_luu_mau = None;
        }
        if self.da_luu_mau.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.nhan_sinh();
        if self.chon_file.is_some() || self.chon_mau.is_some() || self.luu_mau.is_some() || self.doc_nen.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.sinh.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    // ---- Vẽ ----

    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        let ctx = ui.ctx().clone();
        self.nhan_nen(&ctx);
        if self.man_dau() {
            use crate::giao_dien::man_dau::{self, BamManDau};
            // Danh sách mẫu nhúng sẵn trong app (mẫu riêng của đơn vị chọn sau khi mở file biên mục)
            let cot = man_dau::CotPhu {
                tieu_de: "Mẫu mục lục",
                nut: None,
                dong: crate::chuc_nang::muc_luc::core::mau::MAU_CO_SAN.iter().map(|(ten, _)| man_dau::DongPhu { ten: (*ten).to_string(), phu: vec!["Mẫu DOCX có sẵn trong app".to_string()], trang_thai: "Sẵn sàng".to_string(), tot: true }).collect(),
                trong: String::new(),
            };
            match man_dau::ve_day_du(ui, &man_dau::MUC_LUC, None, None, Some(&cot)) {
                Some(BamManDau::MoFile) if self.chon_file.is_none() => self.chon_file = Some(chon_file_nen(&self.file, &ctx, "Chọn file biên mục", DUOI_BIEN_MUC)),
                Some(BamManDau::Dan(p)) => {
                    self.mo_duong_dan(p, &ctx);
                }
                _ => {}
            }
        } else {
            let bk = crate::giao_dien::bang_kieu::bang(&ctx);
            if bk.la_red_hat {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(bk.khe as i8))).show(ui, |ui| self.ve_lam_viec_rh(ui, cfg));
            } else {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 0 })).show(ui, |ui| self.ve_lam_viec(ui, cfg, &ctx));
            }
        }
        if std::mem::take(&mut self.yeu_cau_sinh) {
            self.bam_sinh(cfg);
        }
        self.cac_hop(&ctx, cfg);
    }
}

impl ManMucLuc {
    /// Khung làm việc Cổ điển: hai dòng đầu vào, khung tab Mẫu / Kết quả với sidebar kéo được, dòng đáy.
    fn ve_lam_viec(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc, ctx: &egui::Context) {
        self.hai_dong_dau_vao(ui);
        ui.add_space(8.0);
        egui::Panel::bottom("ml_day").frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 0, right: 0, top: 8, bottom: 8 })).show(ui, |ui| self.dong_day(ui, cfg));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).inner_margin(1)).show(ui, |ui| {
            self.thanh_tab(ui);
            ui.add_space(-ui.spacing().item_spacing.y);
            let du = self.du_lieu.is_some() && self.mau.is_some();
            if self.du_truoc != Some(du) {
                self.trai_gon = !du;
                self.du_truoc = Some(du);
            }
            let trai = if self.trai_gon {
                egui::Panel::left("ml_trai_gon").resizable(false).exact_size(crate::giao_dien::cot_trai::RONG_GON).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
                    crate::giao_dien::cot_trai::day(ui, "ml_day_gon", &mut String::new(), "", &mut self.trai_gon);
                })
            } else {
                egui::Panel::left("ml_trai")
                    .resizable(true)
                    .default_size(self.rong_trai)
                    .size_range(RONG_TRAI_ML.0..=RONG_TRAI_ML.1)
                    .frame(egui::Frame::new().fill(Color32::WHITE))
                    .show(ui, |ui| self.sidebar(ui))
            };
            // Kẻ mờ ngăn sidebar với khung xem bên phải
            let rt = trai.response.rect;
            ui.painter().vline(rt.right().round() - 0.5, rt.y_range(), Stroke::new(1.0, VIEN_NHAT));
            let rong = trai.response.rect.width().round();
            if !self.trai_gon && (rong - self.rong_trai).abs() >= 1.0 && !ctx.input(|i| i.pointer.any_down()) {
                self.rong_trai = rong;
                self.cfg_doi = true;
            }
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| self.khung_phai(ui));
        });
    }
}


/// Hộp chọn file: Windows chạy ở luồng riêng (cửa sổ app không đứng hình) và đánh thức giao diện khi chọn xong;
/// macOS bắt buộc mở trên luồng chính (rfd).
/// Hộp lưu file mẫu (DOCX), cùng cách chạy như `chon_file_nen`.
fn luu_file_nen(ten: &str, ctx: &egui::Context) -> Receiver<Option<PathBuf>> {
    let (gui, nhan) = mpsc::channel();
    let ten = ten.to_string();
    let ctx = ctx.clone();
    let mo = move || {
        let _ = gui.send(rfd::FileDialog::new().set_title("Lưu mẫu mục lục").add_filter("Mẫu Word", &["docx"]).set_file_name(&ten).save_file());
        ctx.request_repaint();
    };
    if cfg!(target_os = "windows") {
        std::thread::spawn(mo);
    } else {
        mo();
    }
    nhan
}

pub(crate) fn chon_file_nen(hien_tai: &str, ctx: &egui::Context, tieu_de: &'static str, duoi: &'static [&'static str]) -> Receiver<Option<PathBuf>> {
    let (gui, nhan) = mpsc::channel();
    let dau = PathBuf::from(hien_tai.trim());
    let ctx = ctx.clone();
    let mo = move || {
        let mut hop = rfd::FileDialog::new().set_title(tieu_de).add_filter("Biên mục / mẫu", duoi);
        if let Some(cha) = dau.parent().filter(|p| p.is_dir()) {
            hop = hop.set_directory(cha);
        }
        let _ = gui.send(hop.pick_file());
        ctx.request_repaint();
    };
    if cfg!(target_os = "windows") {
        std::thread::spawn(mo);
    } else {
        mo();
    }
    nhan
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data/muc_luc/bien_muc_tong_hop.xlsx")
    }

    impl ManMucLuc {
        /// Nạp file biên mục đồng bộ (test không chờ luồng nền).
        pub fn nap_thu(&mut self, p: &Path, sheet: &str, dong: usize) {
            self.file = p.display().to_string();
            self.o_dong = dong.to_string();
            let ma_tran = doc_bang::doc_ma_tran(p, Some(sheet), dong).unwrap();
            self.dong_dau = dong_dau(&ma_tran, dong);
            let bang = doc_bang::tu_ma_tran(ma_tran, dong).unwrap();
            self.du_lieu = Some(DuLieu { khac_nhau: khop::dem_khac_nhau(&bang), ds_sheet: doc_bang::danh_sach_sheet(p).unwrap(), sheet: sheet.into(), bang: Arc::new(bang), duong_dan: p.into() });
            self.ap_rang_buoc();
        }

        pub fn dat_mau_thu(&mut self, ma: &str) {
            self.mau_chon = ma.into();
            self.nap_mau();
        }

        pub fn bo_mau_thu(&mut self) {
            self.bo_mau();
            self.ap_rang_buoc();
        }

        pub fn mo_xem_dong_thu(&mut self) {
            self.xem_dong = true;
        }

        pub fn mo_hop_ghep_thu(&mut self) {
            self.mo_hop_ghep();
            self.mo_hop = Some("nguoi_lap".into());
        }

        pub fn cho_sinh_xong(&mut self) {
            let bat_dau = Instant::now();
            while self.sinh.is_some() {
                assert!(bat_dau.elapsed() < Duration::from_secs(30), "sinh không xong");
                self.nhan_sinh();
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// DOCX chỉ có một đoạn văn, không có bảng chứa biến (mẫu sai yêu cầu).
    pub fn docx_khong_bang() -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file(crate::chuc_nang::muc_luc::core::docx::PART_CHINH, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>MUC LUC VAN BAN</w:t></w:r></w:p><w:p><w:r><w:t>So ho so: {so_ho_so}</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
        z.finish().unwrap().into_inner()
    }

    /// Màn đã nạp fixture + mẫu 01, license giả (`han_ml` lượt Sinh mục lục).
    pub fn man_thu(han_ml: u32) -> ManMucLuc {
        let kt = crate::chung::license::KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(han_ml)));
        kt.mo_app();
        kt.moc().recv().unwrap();
        let mut m = ManMucLuc { license: kt, ..ManMucLuc::tu_cau_hinh(&CauHinhMucLuc { mau: "1".into(), ..Default::default() }) };
        m.nap_thu(&fixture(), "Bien muc", 4);
        m
    }

    #[test]
    fn mac_dinh_chua_chon_mau() {
        let mut m = ManMucLuc::tu_cau_hinh(&CauHinhMucLuc::default());
        assert!(m.mau_chon.is_empty() && m.mau.is_none() && m.loi_mau.is_none());
        m.nap_thu(&fixture(), "Bien muc", 4);
        assert!(!m.co_du_lieu() && m.kq.ho_so.is_empty(), "đọc Excel không tự chọn mẫu");
        assert_eq!(ten_mau(""), "— Chọn mẫu mục lục —");
        m.mau_chon = "1".into();
        m.nap_mau();
        assert!(m.co_du_lieu() && !m.kq.ho_so.is_empty());
    }

    #[test]
    fn dong_dau_10_dong_quanh_tieu_de() {
        let mt: Vec<Vec<String>> = (1..=30).map(|i| vec![i.to_string()]).collect();
        let so = |d: &[(usize, Vec<String>)]| d.iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(so(&dong_dau(&mt, 4)), (1..=10).collect::<Vec<_>>());
        assert_eq!(so(&dong_dau(&mt, 15)), (7..=16).collect::<Vec<_>>(), "thấy dòng tiêu đề và dòng dữ liệu sau nó");
        assert_eq!(so(&dong_dau(&mt[..3], 1)), [1, 2, 3], "file ngắn");
        assert_eq!(dong_dau(&mt, 4)[3].1, ["4"]);
    }

    #[test]
    fn mau_rieng_sai_van_xem_noi_dung_va_bo_mau() {
        let mut m = man_thu(5);
        let p = std::env::temp_dir().join(format!("dema4_mau_sai_{}.docx", std::process::id()));
        std::fs::write(&p, docx_khong_bang()).unwrap();
        m.mau_chon = p.display().to_string();
        m.nap_mau();
        assert!(m.mau.is_none() && m.loi_mau.as_deref().is_some_and(|l| l.starts_with("Mẫu không đúng yêu cầu")));
        assert!(m.trang_mau_loi.as_ref().is_some_and(|t| !t.is_empty()), "vẫn có nội dung để xem");
        m.bo_mau();
        assert!(m.mau_chon.is_empty() && m.trang_mau_loi.is_none() && m.da_bo_mau);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn mo_lai_khong_nap_cai_cu() {
        let cfg = CauHinhMucLuc { file: fixture().display().to_string(), sheet: "Bien muc".into(), dong_tieu_de: 4, mau: "1".into(), bien: "{}".into(), ..Default::default() };
        let m = ManMucLuc::moi(&cfg);
        assert!(m.file.is_empty() && m.mau_chon.is_empty() && m.du_lieu.is_none() && m.doc_nen.is_none() && m.o_dong == "1");
        assert_eq!(m.bien_luu, ("1".to_string(), "{}".to_string()), "giữ cách ghép đã lưu");
        let mut m = man_thu(5);
        m.dat_lai();
        assert!(m.file.is_empty() && m.mau_chon.is_empty() && m.du_lieu.is_none() && m.kq.ho_so.is_empty());
    }

    #[test]
    fn xoa_file_ve_chua_chon() {
        let mut m = man_thu(5);
        m.xem_dong = true;
        m.xoa_file();
        assert!(m.file.is_empty() && m.du_lieu.is_none() && !m.xem_dong && m.dong_dau.is_empty() && m.kq.ho_so.is_empty() && m.cfg_doi);
        assert!(m.mau_chon == "1" && m.mau.is_some(), "mẫu giữ nguyên");
    }

    fn thu_muc(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_gui_ml_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn tu_khop_kiem_tra_va_sinh_docx() {
        let mut m = man_thu(5);
        assert_eq!(m.rb.cot_nhom, "Số hồ sơ");
        assert_eq!(m.rb.cot("stt"), Some("STT"));
        assert!(m.kq.loi.is_empty(), "{:?}", m.kq.loi);
        let n = m.kq.ho_so.len();
        assert!(n > 0 && m.co_the_sinh());
        let ra = thu_muc("sinh");
        let cfg = CauHinhMucLuc { thu_muc_ra: ra.display().to_string(), ..Default::default() };
        m.bam_sinh(&cfg);
        assert!(m.dang_chay());
        m.cho_sinh_xong();
        let x = m.da_sinh.as_ref().expect("popup Đã sinh");
        assert_eq!((x.tk.docx, x.tong), (n, n));
        assert_eq!(std::fs::read_dir(&ra).unwrap().count(), n);
        let _ = std::fs::remove_dir_all(&ra);
    }

    #[test]
    fn het_luot_hien_popup_khong_ghi_file() {
        let mut m = man_thu(0);
        let ra = thu_muc("het_luot");
        m.bam_sinh(&CauHinhMucLuc { thu_muc_ra: ra.display().to_string(), ..Default::default() });
        use crate::chung::license::{ChucNang, QuyetDinh};
        assert!(!m.dang_chay());
        assert_eq!(m.hop_license.as_ref().map(|h| h.qd), Some(QuyetDinh::HetLuot(ChucNang::MucLuc)));
        assert!(!ra.exists());
    }

    #[test]
    fn sua_nguon_va_nhom_theo_cap_nhat_kiem_tra() {
        let mut m = man_thu(5);
        let chua: Vec<String> = m.kq.bien_chua_ghep.clone();
        assert!(chua.contains(&"nguoi_lap".to_string()));
        m.dat_nguon("nguoi_lap", Some(Nguon::Hang("Nguyễn Văn A".into())));
        assert!(!m.kq.bien_chua_ghep.contains(&"nguoi_lap".to_string()));
        assert!(m.cfg_doi, "đổi ràng buộc → ghi cấu hình");
        let mut c = CauHinhMucLuc::default();
        m.ghi_vao(&mut c);
        assert_eq!(RangBuoc::doc_json(&c.bien).unwrap().nguon("nguoi_lap"), Some(&Nguon::Hang("Nguyễn Văn A".into())));
        let truoc = m.kq.ho_so.len();
        m.dat_nhom("STT");
        assert_ne!(m.kq.ho_so.len(), truoc, "đổi Nhóm theo → số hồ sơ đổi");
        // Đổi sang mẫu khác: ràng buộc vẫn lưu kèm đúng mẫu cũ nó thuộc về (không gán sang mẫu mới)
        let mut m3 = man_thu(5);
        m3.dat_nguon("nguoi_lap", Some(Nguon::Hang("A".into())));
        m3.mau_chon = "2".into();
        let mut c3 = CauHinhMucLuc::default();
        m3.ghi_vao(&mut c3);
        assert_eq!(c3.mau, "1");
        assert_eq!(RangBuoc::doc_json(&c3.bien).unwrap().nguon("nguoi_lap"), Some(&Nguon::Hang("A".into())));
        // Mở lại app: ràng buộc đã lưu được áp lại cho đúng mẫu
        let mut m2 = ManMucLuc { bien_luu: (c.mau.clone(), c.bien.clone()), ..man_thu(5) };
        m2.ap_rang_buoc();
        assert_eq!(m2.rb.nguon("nguoi_lap"), Some(&Nguon::Hang("Nguyễn Văn A".into())));
    }
}
