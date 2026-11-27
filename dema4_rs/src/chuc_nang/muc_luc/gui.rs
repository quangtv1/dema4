//! Màn Sinh mục lục hồ sơ (bố cục đã duyệt trong prototype): 2 dòng đầu vào (file biên mục + sheet + dòng tiêu đề;
//! mẫu + Ghép biến), khung tab Mẫu / Kết quả với sidebar kéo được, dòng đáy + nút Sinh mục lục, popup tiến độ / kết quả.
//! Đọc Excel ở luồng nền; kiểm tra dữ liệu chạy lại sau mỗi thay đổi; sinh DOCX ở luồng nền, tính lượt license `muc_luc`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke};

use crate::chung::cau_hinh::{CauHinhMucLuc, RONG_TRAI_ML};
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, NEN, NEN_TIEU_DE, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::{nut, nut_mau};
use crate::chuc_nang::muc_luc::loi::doc_bang::{self, BangDuLieu};
use crate::chuc_nang::muc_luc::loi::kiem_tra::{self, KetQuaKiemTra};
use crate::chuc_nang::muc_luc::loi::mau::{self, MauDaBien};
use crate::chuc_nang::muc_luc::loi::mo_phong::{self, Khoi};
use crate::chuc_nang::muc_luc::loi::{khop, sinh, Nguon, RangBuoc};

mod bang_bien;
mod chay;
mod hop_ghep;
mod trang;

use bang_bien::{Loai, NhomBien};

pub const TIEU_DE: &str = "Sinh mục lục hồ sơ (Giải pháp số Sao Mai)";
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Mau,
    KetQua,
}

/// Ô chọn như prototype: nền `nen`, viền `vien`, bo 3 px; rê chuột viền đậm hơn.
pub(crate) fn kieu_o_chon(ui: &mut egui::Ui, nen: Color32, vien: Color32) {
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.weak_bg_fill = nen;
        v.bg_fill = nen;
        v.corner_radius = egui::CornerRadius::same(3);
        v.bg_stroke = Stroke::new(1.0, vien);
        v.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_gray(0x8A));
}

/// Mũi tên ⌄ nét mảnh của ô chọn (thay tam giác đặc mặc định của egui).
pub(crate) fn mui_ten_chon(ui: &egui::Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let c = r.center();
    let mau = if ui.is_enabled() { Color32::from_gray(0x55) } else { CHU_MO };
    ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.5, -2.0), c + egui::vec2(0.0, 2.5), c + egui::vec2(4.5, -2.0)], Stroke::new(1.3, mau)));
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
    doc_nen: Option<Receiver<(Result<DuLieu, String>, Vec<(usize, Vec<String>)>)>>,
    chon_file: Option<Receiver<Option<PathBuf>>>,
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
    /// Hộp Ghép biến đang mở: ràng buộc lúc mở (Huỷ trả lại); `mo_hop` = biến đang sửa trong hộp.
    hop_ghep: Option<RangBuoc>,
    mo_hop: Option<String>,
    /// Lựa chọn thay đổi → ghi `.dema4_saomai.cfg` (gui.rs ghi).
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
    pub fn muc_gan_day(&self) -> Option<crate::app::gan_day::MucGanDay> {
        use crate::app::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        let d = self.du_lieu.as_ref()?;
        let chu = self.so_da_sinh.map_or_else(|| "Chưa sinh".into(), |n| format!("Đã sinh {} mục lục", so(n)));
        let mut m = MucGanDay::moi(ChucNang::MucLuc, d.duong_dan.display().to_string(), TinhTrang { chu, ..Default::default() });
        m.sheet = Some(d.sheet.clone());
        m.dong_tieu_de = Some(self.dong_tieu_de() as u32);
        m.mau = (!self.mau_chon.is_empty()).then(|| self.mau_chon.clone());
        Some(m)
    }

    /// Mở từ Làm tiếp gần đây: file biên mục + sheet + dòng tiêu đề + mẫu (đọc ở luồng nền như khi chọn file).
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
                        self.file = p.display().to_string();
                        self.cfg_doi = true;
                        self.doc_du_lieu(Some(ctx), None);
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
                egui::Panel::left("ml_trai_gon").resizable(false).exact_size(crate::chuc_nang::tach_van_ban::gui::cot_trai::RONG_GON).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
                    crate::chuc_nang::tach_van_ban::gui::cot_trai::day(ui, "ml_day_gon", &mut String::new(), "", &mut self.trai_gon);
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
        if std::mem::take(&mut self.yeu_cau_sinh) {
            self.bam_sinh(cfg);
        }
        self.cac_hop(&ctx, cfg);
    }

    fn nhan_co_dinh(ui: &mut egui::Ui, chu: &str) -> egui::Response {
        ui.allocate_ui_with_layout(egui::vec2(RONG_NHAN, 26.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(RONG_NHAN);
            ui.label(chu)
        })
        .inner
    }

    /// Ô số Dòng tiêu đề có cột ▲▼ bên phải; trả về true khi giá trị đã chốt (rời ô / bấm tăng giảm) → đọc lại file.
    fn o_so_dong(&mut self, ui: &mut egui::Ui, bat: bool) -> (bool, egui::Response) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(RONG_O_SO, 26.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, 2.0, if bat { Color32::WHITE } else { NEN });
        let o_chu = Rect::from_min_max(r.min + egui::vec2(4.0, 1.0), egui::pos2(r.right() - RONG_TANG_GIAM - 4.0, r.bottom() - 1.0));
        // Ô chữ vẽ trong ui con (không chiếm chỗ thêm trong hàng)
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu).layout(Layout::left_to_right(Align::Center)));
        let te = con.add_sized(o_chu.size(), egui::TextEdit::singleline(&mut self.o_dong).frame(egui::Frame::NONE).align(egui::Align2::RIGHT_CENTER).interactive(bat));
        let mut chot = te.lost_focus();
        let cot = Rect::from_min_max(egui::pos2(r.right() - RONG_TANG_GIAM, r.top()), r.max);
        p.vline(cot.left(), r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        let mau = if bat { Color32::from_gray(0x55) } else { CHU_MO };
        for (k, (ten, len)) in [("Tăng dòng tiêu đề", true), ("Giảm dòng tiêu đề", false)].into_iter().enumerate() {
            let o = Rect::from_min_size(egui::pos2(cot.left(), cot.top() + k as f32 * 13.0), egui::vec2(RONG_TANG_GIAM, 13.0));
            let ph = ui.interact(o, ui.scope_id().with(("ml_tang_giam", k)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
            if bat && ph.hovered() {
                p.rect_filled(o.shrink(1.0), 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            let c = o.center();
            let d = if len { -1.0 } else { 1.0 };
            p.add(egui::Shape::line(vec![c + egui::vec2(-3.0, -1.5 * d), c + egui::vec2(0.0, 1.5 * d), c + egui::vec2(3.0, -1.5 * d)], Stroke::new(1.2, mau)));
            if ph.clicked() {
                let n = self.dong_tieu_de();
                self.o_dong = if len { n + 1 } else { n.saturating_sub(1).max(1) }.to_string();
                chot = true;
            }
        }
        p.rect_stroke(r, 2.0, Stroke::new(1.0, if te.has_focus() { crate::giao_dien::chu_de::VIEN_TAB_CHON } else { VIEN }), egui::StrokeKind::Inside);
        (chot, te)
    }

    /// Bảng dưới dòng 1: các dòng đầu sheet, cột đầu = số dòng như Excel; dòng tiêu đề tô nền xanh nhạt + đậm,
    /// dòng phía trên nó chữ mờ (bị bỏ qua) — dữ liệu lấy từ dòng ngay sau dòng tô nền. Cột co theo chữ, cuộn ngang.
    fn xem_dong_dau(ui: &mut egui::Ui, dau: &[(usize, Vec<String>)], dong_tieu_de: usize) {
        const CAO: f32 = 22.0;
        const NEN_DAU: Color32 = Color32::from_rgb(0xDC, 0xE8, 0xF7);
        let f = egui::FontId::proportional(12.0);
        let f_dam = egui::FontId::new(12.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into()));
        let do_rong = |chu: &str, font: &egui::FontId| ui.fonts_mut(|x| x.layout_no_wrap(chu.into(), font.clone(), CHU).size().x);
        let so_cot = dau.iter().map(|(_, d)| d.iter().rposition(|o| !o.is_empty()).map_or(0, |i| i + 1)).max().unwrap_or(0).max(1);
        let rong_so = dau.iter().map(|(n, _)| do_rong(&n.to_string(), &f)).fold(0.0, f32::max) + 20.0;
        let rong: Vec<f32> = (0..so_cot)
            .map(|c| {
                let max = dau.iter().map(|(n, d)| d.get(c).map_or(0.0, |o| do_rong(o, if *n == dong_tieu_de { &f_dam } else { &f }))).fold(0.0, f32::max);
                (max + 20.0).clamp(40.0, 180.0)
            })
            .collect();
        ui.add_space(6.0 - ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            ui.add_space(RONG_NHAN + ui.spacing().item_spacing.x);
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).show(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("ml_xem_dong").auto_shrink([false, true]).show(ui, |ui| {
                    let tong = rong_so + rong.iter().sum::<f32>();
                    let (r, _) = ui.allocate_exact_size(egui::vec2(tong.max(ui.available_width()), dau.len() as f32 * CAO), Sense::hover());
                    let p = ui.painter_at(r);
                    let ke = Stroke::new(1.0, VIEN_NHAT);
                    p.rect_filled(Rect::from_min_size(r.min, egui::vec2(rong_so, r.height())), 0.0, Color32::from_gray(0xF3));
                    for (k, (n, d)) in dau.iter().enumerate() {
                        let y = r.top() + k as f32 * CAO;
                        let la_dau = *n == dong_tieu_de;
                        if la_dau {
                            p.rect_filled(Rect::from_min_size(egui::pos2(r.left(), y), egui::vec2(r.width(), CAO)), 0.0, NEN_DAU);
                        }
                        let (font, mau) = if la_dau { (&f_dam, CHU) } else if *n < dong_tieu_de { (&f, CHU_MO) } else { (&f, CHU) };
                        let g = ui.fonts_mut(|x| x.layout_no_wrap(n.to_string(), f.clone(), CHU_PHU));
                        p.galley(egui::pos2(r.left() + rong_so - 10.0 - g.size().x, y + (CAO - g.size().y) / 2.0), g, CHU_PHU);
                        let mut x = r.left() + rong_so;
                        for (c, w) in rong.iter().enumerate() {
                            let mut job = egui::text::LayoutJob::single_section(d.get(c).cloned().unwrap_or_default(), egui::TextFormat { font_id: font.clone(), color: mau, ..Default::default() });
                            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 20.0);
                            let g = ui.fonts_mut(|x| x.layout_job(job));
                            p.galley(egui::pos2(x + 10.0, y + (CAO - g.size().y) / 2.0), g, mau);
                            x += w;
                            p.vline(x - 0.5, egui::Rangef::new(y, y + CAO), ke);
                        }
                        p.hline(r.x_range(), y + CAO - 0.5, ke);
                    }
                    p.vline(r.left() + rong_so - 0.5, r.y_range(), ke);
                });
            });
        });
    }

    fn hai_dong_dau_vao(&mut self, ui: &mut egui::Ui) {
        let khoa = self.sinh.is_some();
        let khe = ui.spacing().item_spacing.x;
        let rong_o = |ui: &egui::Ui| ui.available_width() - crate::giao_dien::widget::RONG_NUT - RONG_KHOI_PHAI - 3.0 * khe - 3.0;
        ui.horizontal(|ui| {
            let nhan = Self::nhan_co_dinh(ui, "File biên mục:");
            let w = rong_o(ui);
            let r = ui.add_enabled(!khoa, egui::TextEdit::singleline(&mut self.file).hint_text("Chọn file Excel (.xlsx .xlsb .xls) hoặc CSV").desired_width(w).margin(Margin { left: 14, ..crate::giao_dien::widget::LE_O_CO_NUT_XOA })).labelled_by(nhan.id);
            // Nút ⓧ cuối ô đường dẫn: xoá file đã chọn, về trạng thái chưa chọn
            if !khoa && !self.file.is_empty() && crate::giao_dien::widget::nut_xoa_trong_o(ui, r.rect, "Xoá đường dẫn") {
                self.xoa_file();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.file.trim().is_empty() {
                self.doc_du_lieu(Some(ui.ctx()), None);
            }
            if ui.add_enabled(!khoa && self.chon_file.is_none(), nut("Chọn")).clicked() {
                self.chon_file = Some(chon_file_nen(&self.file, ui.ctx(), "Chọn file biên mục", &["xlsx", "xlsb", "xls", "xlsm", "csv"]));
            }
            ui.add_space(10.0);
            // Xếp từ phải sang trái: mép phải cố định (thẳng nút Ghép biến… dòng dưới), ô sheet lấy phần còn lại
            ui.allocate_ui_with_layout(egui::vec2(RONG_KHOI_PHAI, 26.0), Layout::right_to_left(Align::Center), |ui| {
                let co_dau = !self.dong_dau.is_empty();
                let nut_xo = ui.add_enabled(co_dau, egui::Button::new("").min_size(egui::vec2(RONG_NUT_XO, 26.0)));
                let c = nut_xo.rect.center();
                let mau = if co_dau { Color32::from_gray(0x55) } else { CHU_MO };
                let (a, b) = if self.xem_dong { (2.0, -2.5) } else { (-2.0, 2.5) };
                ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.5, a), c + egui::vec2(0.0, b), c + egui::vec2(4.5, a)], Stroke::new(1.3, mau)));
                nut_xo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, co_dau, "Xem các dòng đầu sheet"));
                if nut_xo.on_hover_text("Xem 10 dòng đầu sheet — dòng tô nền là Dòng tiêu đề, dữ liệu lấy từ dòng sau nó").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                    self.xem_dong = !self.xem_dong;
                }
                let (chot, o_so) = self.o_so_dong(ui, !khoa);
                let nhan_dong = ui.label(RichText::new("Dòng tiêu đề").color(CHU_PHU));
                o_so.labelled_by(nhan_dong.id);
                if chot && !self.file.trim().is_empty() {
                    let sheet = self.du_lieu.as_ref().map(|d| d.sheet.clone());
                    self.doc_du_lieu(Some(ui.ctx()), sheet);
                }
                // Ô sheet không nhãn: chưa đọc file → mờ, chữ gợi ý "Chọn sheet" trong ô
                let co = self.du_lieu.is_some();
                let ds: Vec<String> = self.du_lieu.as_ref().map(|d| d.ds_sheet.clone()).unwrap_or_default();
                let hien = self.du_lieu.as_ref().map(|d| d.sheet.clone()).unwrap_or_default();
                let mut chon = None;
                ui.add_enabled_ui(!khoa && co, |ui| {
                    kieu_o_chon(ui, Color32::WHITE, VIEN);
                    egui::ComboBox::from_id_salt("ml_sheet")
                        .icon(mui_ten_chon)
                        .width(ui.available_width())
                        .selected_text(if hien.is_empty() { RichText::new("Chọn sheet").color(CHU_MO) } else { RichText::new(hien.clone()) })
                        .show_ui(ui, |ui| {
                            for s in &ds {
                                if ui.selectable_label(*s == hien, s).clicked() {
                                    chon = Some(s.clone());
                                }
                            }
                        })
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, co, "Sheet"));
                });
                if let Some(s) = chon {
                    self.doc_du_lieu(Some(ui.ctx()), Some(s));
                }
            });
        });
        if self.xem_dong && !self.dong_dau.is_empty() {
            Self::xem_dong_dau(ui, &self.dong_dau, self.dong_tieu_de());
        }
        ui.add_space(8.0 - ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            let nhan_mau = Self::nhan_co_dinh(ui, "Mẫu mục lục:");
            let w = rong_o(ui);
            let mut chon = None;
            let mut xoa_mau = false;
            // Mẫu riêng: hiện đường dẫn đầy đủ (dài thì cắt bớt đầu, giữ tên file) + ⓧ; mẫu có sẵn: tên + link "Lưu mẫu"
            let rieng = !self.mau_chon.is_empty() && self.mau_chon.parse::<usize>().is_err();
            let hien = if rieng { rut_gon_trai(ui, &self.mau_chon, w - 44.0) } else { ten_mau(&self.mau_chon) };
            ui.add_enabled_ui(!khoa, |ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                // ComboBox vẽ rộng hơn ô chữ cùng tham số 1 px (đo trên ảnh chụp ở nhiều cỡ) → trừ để thẳng ô đường dẫn dòng trên
                // Không vẽ mũi tên (bấm cả ô vẫn mở danh sách); đuôi ô dành cho "Lưu mẫu" + ⓧ
                let ph = egui::ComboBox::from_id_salt("ml_mau").icon(|_, _, _, _| {}).width(w - 1.0).selected_text(hien).show_ui(ui, |ui| {
                    for (i, (ten, _)) in mau::MAU_CO_SAN.iter().enumerate() {
                        let ma = (i + 1).to_string();
                        if ui.selectable_label(self.mau_chon == ma, *ten).clicked() {
                            chon = Some(ma);
                        }
                    }
                    if self.mau_chon.parse::<usize>().is_err() {
                        let _ = ui.selectable_label(true, ten_mau(&self.mau_chon));
                    }
                });
                let o = ph.response.rect;
                let ph = ph.response.labelled_by(nhan_mau.id);
                if rieng {
                    ph.on_hover_text(self.mau_chon.as_str());
                }
                if self.mau_chon.is_empty() {
                    return;
                }
                // ⓧ bỏ mẫu (mọi mẫu) ngay trước mũi tên; mẫu có sẵn thêm link "Lưu mẫu" bên trái ⓧ
                xoa_mau = !khoa && crate::giao_dien::widget::nut_xoa_trong_o(ui, o, "Bỏ mẫu");
                if rieng {
                    return;
                }
                // Link "Lưu mẫu": chữ xám, rê chuột → đen + gạch chân
                let f = egui::FontId::proportional(12.0);
                let rong_chu = ui.fonts_mut(|x| x.layout_no_wrap("Lưu mẫu".into(), f.clone(), CHU).size().x);
                let r = Rect::from_center_size(egui::pos2(o.right() - 32.0 - rong_chu / 2.0, o.center().y), egui::vec2(rong_chu + 8.0, 18.0));
                let link = ui.interact(r, ui.scope_id().with("ml_luu_mau"), if khoa { Sense::hover() } else { Sense::click() });
                link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, !khoa, "Lưu mẫu"));
                let re = link.hovered() && !khoa;
                let g = ui.painter().layout_no_wrap("Lưu mẫu".into(), f, if re { CHU } else { CHU_PHU });
                let goc = egui::pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0);
                if re {
                    ui.painter().hline(goc.x..=goc.x + g.size().x, goc.y + g.size().y - 1.0, Stroke::new(1.0, CHU));
                }
                ui.painter().galley(goc, g, CHU);
                if link.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Lưu mẫu đang chọn ra file DOCX — sửa trong Word rồi bấm Chọn để dùng làm mẫu riêng").clicked() && self.luu_mau.is_none() {
                    let ten = match self.mau_chon.parse::<usize>() {
                        Ok(_) => format!("{}.docx", khop::ten_file_khong_dau(&ten_mau(&self.mau_chon))),
                        Err(_) => Path::new(&self.mau_chon).file_name().map_or_else(|| "mau_muc_luc.docx".into(), |s| s.to_string_lossy().into_owned()),
                    };
                    self.luu_mau = Some(luu_file_nen(&ten, ui.ctx()));
                }
            });
            if xoa_mau {
                self.bo_mau();
                self.ap_rang_buoc();
            }
            if let Some(ma) = chon {
                self.mau_chon = ma;
                self.cfg_doi = true;
                self.tab = Tab::Mau;
                self.nap_mau();
            }
            if ui.add_enabled(!khoa && self.chon_mau.is_none(), nut("Chọn")).on_hover_text("Chọn mẫu DOCX riêng của đơn vị").clicked() {
                self.chon_mau = Some(chon_file_nen(&self.mau_chon, ui.ctx(), "Chọn mẫu mục lục (DOCX)", &["docx"]));
            }
            ui.add_space(10.0);
            let bat = !khoa && self.co_du_lieu();
            if ui.add_enabled(bat, egui::Button::new("Ghép biến…").min_size(egui::vec2(RONG_KHOI_PHAI, 26.0))).on_hover_text("Chọn nguồn dữ liệu cho từng biến của mẫu").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                self.mo_hop_ghep();
            }
        });
    }

    fn thanh_tab(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_TAB), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, NEN_TIEU_DE);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let co = self.co_du_lieu();
        let (tong_bien, chua) = self.mau.as_ref().map_or((0, 0), |m| (m.nhom.tong(), m.nhom.nhom.iter().flatten().filter(|b| m.nhom.loai(&self.rb, b) == Loai::ChuaGhep).count()));
        let co_mau = self.mau.is_some();
        let ds = [
            (Tab::Mau, co_mau, if co { format!("Mẫu ({}/{} biến)", tong_bien - chua, tong_bien) } else if co_mau { format!("Mẫu ({tong_bien} biến)") } else { "Mẫu".into() }),
            (Tab::KetQua, co, if co { format!("Kết quả ({})", so_nguyen(self.kq.ho_so.len())) } else { "Kết quả".into() }),
        ];
        // 2 tab chia đôi bề rộng sidebar (co giãn theo sidebar)
        let rong = (self.rong_trai / 2.0).round();
        for (i, (tab, co, chu)) in ds.iter().enumerate() {
            let co = *co;
            // Chưa có file: tab Mẫu là tab duy nhất xem được
            let chon = co && (self.tab == *tab || (*tab == Tab::Mau && self.du_lieu.is_none()));
            let r = Rect::from_min_size(egui::pos2(rect.left() + i as f32 * rong, rect.top()), egui::vec2(rong, CAO_TAB));
            let ph = ui.interact(r, ui.scope_id().with(("ml_tab", i)), if co { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, co, chon, chu));
            if chon {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NEN_TAB_CHON);
                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, VIEN_TAB_CHON));
            } else if co && ph.hovered() {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            let font = if chon { egui::FontId::new(13.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())) } else { egui::FontId::proportional(13.0) };
            let mut job = egui::text::LayoutJob::single_section(chu.clone(), egui::TextFormat { font_id: font, color: if co { CHU } else { CHU_MO }, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width(rong - 12.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            ui.painter().galley(r.center() - g.size() / 2.0, g, CHU);
            if ph.clicked() {
                self.tab = *tab;
            }
        }
        // Cảnh báo đầu khung: biến chưa ghép · hồ sơ cần xem / lỗi chặn — bấm tới hồ sơ đầu tiên
        let mut phan = Vec::new();
        if co && chua > 0 {
            phan.push(format!("{chua} biến chưa ghép"));
        }
        let loi_hs: Vec<usize> = self.canh_bao_hs.iter().enumerate().filter(|(_, c)| c.is_some()).map(|(i, _)| i).collect();
        if !loi_hs.is_empty() {
            let ten: Vec<String> = loi_hs.iter().take(3).map(|&i| self.kq.ho_so[i].khoa.clone()).collect();
            phan.push(format!("{} hồ sơ cần xem ({}{})", loi_hs.len(), ten.join(", "), if loi_hs.len() > 3 { ", …" } else { "" }));
        }
        let loi_chan = self.loi_doc.clone().or_else(|| self.loi_mau.clone()).or_else(|| self.kq.loi.first().cloned());
        let chu = match &loi_chan {
            Some(l) => format!("Kiểm tra: {l}"),
            None if phan.is_empty() => String::new(),
            None => format!("Kiểm tra: {}", phan.join(" · ")),
        };
        if !chu.is_empty() {
            let mau = if loi_chan.is_some() { DO } else { CAM };
            let x_trai = rect.left() + 2.0 * rong + 30.0;
            let mut job = egui::text::LayoutJob::single_section(chu.clone(), egui::TextFormat { font_id: egui::FontId::proportional(12.0), color: mau, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - 12.0 - x_trai).max(20.0));
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let r = Rect::from_min_size(egui::pos2(rect.right() - 12.0 - g.size().x, rect.center().y - g.size().y / 2.0), g.size());
            ui.painter().galley(r.min, g, mau);
            let ph = ui.interact(r, ui.scope_id().with("ml_canh_bao"), Sense::click()).on_hover_text(&chu);
            if let Some(&i) = loi_hs.first() {
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.tab = Tab::KetQua;
                    self.hs = i;
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let co = self.co_du_lieu();
        let mau_tab = co && self.tab == Tab::Mau;
        // Có mẫu, chưa có file: bảng biến chỉ xem (Lấy từ chờ file biên mục)
        if !co {
            if let Some(m) = &self.mau {
                let v = bang_bien::VaoBang { nhom: &m.nhom, rb: &self.rb, cot: &[], khac_nhau: &[], mo: None, sang: self.sang.as_deref(), chi_xem: true };
                let mut re = None;
                bang_bien::ve(ui, &v, &mut self.o_go, &mut re);
                if ui.ui_contains_pointer() {
                    self.sang = re;
                }
            }
            return;
        }
        // Chân sidebar chỉ ở tab Mẫu: hàng "Nhóm theo"
        if mau_tab {
            egui::Panel::bottom("ml_day_trai").exact_size(crate::chuc_nang::tach_van_ban::gui::cot_trai::CAO_DAY).frame(egui::Frame::new().fill(Color32::from_gray(0xFA))).show(ui, |ui| {
                let d = self.du_lieu.as_ref().expect("có dữ liệu");
                if let Some(c) = bang_bien::hang_nhom_theo(ui, &d.bang.tieu_de, &d.khac_nhau, &self.rb.cot_nhom) {
                    self.dat_nhom(&c);
                }
            });
        }
        if !co {
            return;
        }
        match self.tab {
            Tab::Mau => {
                let (Some(m), Some(d)) = (&self.mau, &self.du_lieu) else { return };
                let mut re = None;
                let v = bang_bien::VaoBang { nhom: &m.nhom, rb: &self.rb, cot: &d.bang.tieu_de, khac_nhau: &d.khac_nhau, mo: self.mo.as_deref(), sang: self.sang.as_deref(), chi_xem: false };
                let viec = bang_bien::ve(ui, &v, &mut self.o_go, &mut re);
                if ui.ui_contains_pointer() {
                    self.sang = re;
                }
                for v in viec {
                    match v {
                        bang_bien::Viec::MoSua(b) => {
                            self.o_go = match self.rb.nguon(&b) {
                                Some(Nguon::Hang(h)) => h.clone(),
                                _ => String::new(),
                            };
                            self.mo = Some(b);
                        }
                        bang_bien::Viec::DongSua => self.mo = None,
                        bang_bien::Viec::DatNguon(b, n) => self.dat_nguon(&b, n),
                    }
                }
            }
            Tab::KetQua => self.bang_ho_so(ui),
        }
    }

    fn bang_ho_so(&mut self, ui: &mut egui::Ui) {
        use crate::chuc_nang::tach_van_ban::gui::{bat_dau_bang, ke_duoi, o_so, CAO_DAU_BANG, CAO_DONG_BANG, VACH_DONG};
        use egui_extras::{Column, TableBuilder};
        let hien: Vec<usize> = (0..self.kq.ho_so.len()).collect();
        // Dải tiêu đề bảng hồ sơ cùng nền tiêu đề bảng biến (tab Mẫu)
        let dau = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), CAO_DAU_BANG));
        bat_dau_bang(ui);
        ui.painter().rect_filled(dau, 0.0, bang_bien::NEN_DAI_DAU);
        ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut chon = None;
        TableBuilder::new(ui)
            .id_salt("ml_ho_so")
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(28.0))
            .column(Column::remainder().at_least(60.0).clip(true))
            .column(Column::exact(64.0))
            .column(Column::exact(28.0))
            .header(CAO_DAU_BANG, |mut h| {
                for (i, t) in ["#", "Hồ sơ", "Số dòng", ""].into_iter().enumerate() {
                    h.col(|ui| o_so(ui, RichText::new(t).color(CHU_PHU), i != 1));
                }
            })
            .body(|body| {
                body.rows(CAO_DONG_BANG, hien.len(), |mut row| {
                    let i = hien[row.index()];
                    let h = &self.kq.ho_so[i];
                    row.set_selected(i == self.hs);
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new((i + 1).to_string()).color(CHU_PHU), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new(if h.khoa.is_empty() { "(trống)" } else { h.khoa.as_str() }), false);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new(so_nguyen(h.dong.len())), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        if let Some(c) = &self.canh_bao_hs[i] {
                            let r = Rect::from_center_size(ui.max_rect().center(), egui::vec2(13.0, 13.0));
                            trang::dau_canh_bao(ui.painter(), r, CAM);
                            ui.interact(ui.max_rect(), ui.scope_id().with(("ml_canh_hs", i)), Sense::hover()).on_hover_text(c);
                        }
                    });
                    if row.response().clicked() {
                        chon = Some(i);
                    }
                });
            });
        if let Some(i) = chon {
            self.hs = i;
        }
    }

    fn thanh_cong_cu(&mut self, ui: &mut egui::Ui, trai: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), bang_bien::CAO_DAU), Sense::hover());
        ui.painter().rect_filled(r, 0.0, bang_bien::NEN_DAI_DAU);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(12.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
        con.spacing_mut().item_spacing.x = 6.0;
        trai(self, &mut con);
        con.with_layout(Layout::right_to_left(Align::Center), |ui| {
            use crate::giao_dien::bieu_tuong::{nut as nut_icon, BieuTuong};
            if nut_icon(ui, BieuTuong::KinhCong, "Phóng to", self.zoom < 2.0).clicked() {
                self.zoom = (self.zoom + 0.25).min(2.0);
            }
            ui.label(RichText::new(format!("{} %", (self.zoom * 100.0).round())).size(12.0).color(CHU_PHU));
            if nut_icon(ui, BieuTuong::KinhTru, "Thu nhỏ", self.zoom > 0.5).clicked() {
                self.zoom = (self.zoom - 0.25).max(0.5);
            }
        });
    }

    fn khung_phai(&mut self, ui: &mut egui::Ui) {
        if self.mau.is_none() {
            // Mẫu không đúng yêu cầu: vẫn hiện nội dung mẫu, dải cảnh báo phía trên
            if let Some(trang) = &self.trang_mau_loi {
                let mau_chip = |_: &str| Loai::ChuaGhep.mau();
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: Some(&mau_chip), sang: None };
                trang::ve(ui, "ml_trang_mau_loi", trang, &kieu, self.loi_mau.as_deref());
                return;
            }
            // Đã có file (hoặc vừa bỏ mẫu riêng) mà chưa có mẫu → làm nổi bước 2
            let noi_bat = (self.mau_chon.is_empty() && (self.da_bo_mau || self.du_lieu.is_some())).then_some(2);
            egui::Frame::new().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let dang_doc = self.doc_nen.is_some();
                if let Some(crate::app::gioi_thieu::Bam::Chon) = crate::app::gioi_thieu::ve_noi_bat(ui, &crate::app::gioi_thieu::MUC_LUC, noi_bat) {
                    if !dang_doc && self.chon_file.is_none() {
                        self.chon_file = Some(chon_file_nen(&self.file, ui.ctx(), "Chọn file biên mục", &["xlsx", "xlsb", "xls", "xlsm", "csv"]));
                    }
                }
            });
            return;
        }
        // Chọn mẫu trước file biên mục: chỉ xem tab Mẫu (màu theo vùng, chưa có "chưa ghép")
        let co_file = self.du_lieu.is_some();
        match if co_file { self.tab } else { Tab::Mau } {
            Tab::Mau => {
                // Chú thích màu kèm số biến từng loại (loại không có biến thì ẩn); số chưa ghép đậm cam
                let dem: Vec<(Loai, &str, usize)> = self.mau.as_ref().map_or_else(Vec::new, |m| {
                    let loai = |b: &str| if co_file { m.nhom.loai(&self.rb, b) } else { m.nhom.loai_vung(b) };
                    let so = |l: Loai| m.nhom.nhom.iter().flatten().filter(|b| loai(b) == l).count();
                    [(Loai::ThongTin, "thông tin hồ sơ"), (Loai::Bang, "bảng văn bản"), (Loai::TuDong, "tự động"), (Loai::ChuaGhep, "chưa ghép")].into_iter().map(|(l, t)| (l, t, so(l))).filter(|x| x.2 > 0).collect()
                });
                self.thanh_cong_cu(ui, |_, ui| {
                    for (loai, ten, so) in dem {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, loai.mau().0);
                        ui.label(RichText::new(ten).size(11.5).color(CHU_PHU));
                        let so = crate::giao_dien::chu_de::ChuDam::dam(RichText::new(so.to_string()).size(11.5));
                        ui.label(if loai == Loai::ChuaGhep { so.color(Color32::from_rgb(0xB8, 0x5F, 0x00)) } else { so.color(CHU) });
                        ui.add_space(6.0);
                    }
                    let goi_y = if co_file { "· bấm biến trên trang để sửa nguồn" } else { "· chọn file biên mục để ghép biến" };
                    ui.label(RichText::new(goi_y).size(11.5).color(CHU_MO));
                });
                let Some(m) = &self.mau else { return };
                let nhom = &m.nhom;
                let rb = &self.rb;
                let mau_chip = |t: &str| if co_file { nhom.loai(rb, t).mau() } else { nhom.loai_vung(t).mau() };
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: Some(&mau_chip), sang: self.sang.as_deref() };
                let ph = trang::ve(ui, "ml_trang_mau", &m.trang, &kieu, None);
                if ui.ui_contains_pointer() {
                    self.sang = ph.re;
                }
                if let Some(b) = ph.bam.filter(|_| co_file) {
                    if !m.nhom.nhom[2].contains(&b) {
                        self.o_go = match self.rb.nguon(&b) {
                            Some(Nguon::Hang(h)) => h.clone(),
                            _ => String::new(),
                        };
                        self.mo = Some(b);
                    }
                }
            }
            Tab::KetQua => {
                let n = self.kq.ho_so.len();
                if n == 0 {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| ui.label(RichText::new("Chưa có hồ sơ — kiểm tra cột Nhóm theo / dòng tiêu đề").color(CHU_PHU)));
                    return;
                }
                self.hs = self.hs.min(n - 1);
                let ten = self.kq.ho_so[self.hs].khoa.clone();
                let so_dong = self.kq.ho_so[self.hs].dong.len();
                self.thanh_cong_cu(ui, |s, ui| {
                    use crate::giao_dien::bieu_tuong::{nut as nut_icon, BieuTuong};
                    if nut_icon(ui, BieuTuong::TraiChevron, "Hồ sơ trước", s.hs > 0).clicked() {
                        s.hs -= 1;
                    }
                    ui.label(RichText::new(format!("{} / {}", s.hs + 1, n)).size(12.0));
                    if nut_icon(ui, BieuTuong::PhaiChevron, "Hồ sơ sau", s.hs + 1 < n).clicked() {
                        s.hs += 1;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Mục lục hồ sơ {ten} · {so_dong} dòng")).size(12.0).color(CHU_PHU));
                });
                if self.trang_kq.as_ref().is_none_or(|(h, p, _)| *h != self.hs || *p != self.phien_rb) {
                    let khoi = match (&self.mau, &self.du_lieu) {
                        (Some(m), Some(d)) => crate::chuc_nang::muc_luc::loi::ghep::ghep(&m.db, &d.bang, &self.kq.ho_so[self.hs], &self.rb).and_then(|b| mo_phong::mo_phong(&b)).unwrap_or_else(|e| {
                            // Không dựng được trang xem trước: hiện lý do trên trang thay vì trang trắng
                            vec![Khoi::Doan(mo_phong::Doan { chu: format!("Không xem trước được hồ sơ này: {e}"), can: mo_phong::Can::Trai, dam: false, co: None })]
                        }),
                        _ => Vec::new(),
                    };
                    self.trang_kq = Some((self.hs, self.phien_rb, khoi));
                }
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: None, sang: None };
                let canh_bao = self.canh_bao_hs.get(self.hs).cloned().flatten();
                if let Some((_, _, khoi)) = &self.trang_kq {
                    trang::ve(ui, "ml_trang_kq", khoi, &kieu, canh_bao.as_deref());
                }
            }
        }
    }

    fn dong_day(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        ui.horizontal(|ui| {
            if self.sinh.is_none() {
                if let Some((kq, _)) = &self.da_luu_mau {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                    crate::giao_dien::bieu_tuong::ve(ui.painter(), r, crate::giao_dien::bieu_tuong::BieuTuong::ThongTin, CHU_PHU);
                    match kq {
                        Ok(p) => {
                            ui.label(RichText::new(format!("Đã lưu mẫu {}: {}", ten_mau(&self.mau_chon), p.display())).color(CHU_PHU));
                            if ui.link("Mở thư mục").clicked() {
                                if let Some(cha) = p.parent() {
                                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(cha);
                                }
                            }
                        }
                        Err(e) => {
                            ui.label(RichText::new(format!("Không lưu được mẫu: {e}")).color(DO));
                        }
                    }
                    self.nut_day(ui, cfg);
                    return;
                }
            }
            // Như prototype: nhãn xám, số đậm ("Hồ sơ: **22**; Văn bản: **326**")
            let (thuong, dam) = (crate::giao_dien::widget::chu_dong(CHU_PHU, false), crate::giao_dien::widget::chu_dong(CHU, true));
            let mut job = egui::text::LayoutJob::default();
            match &self.sinh {
                Some(s) => {
                    job.append("Đang sinh ", 0.0, thuong.clone());
                    job.append(&format!("{}/{}", (s.i + 1).min(s.tong), s.tong), 0.0, dam.clone());
                    job.append(&format!(" hồ sơ · {} · đã chạy {}", s.ten, crate::giao_dien::dinh_dang::gio_phut_giay(s.bat_dau.elapsed())), 0.0, thuong.clone());
                }
                None if self.co_du_lieu() => {
                    for (i, (ten, so)) in [("Hồ sơ", self.kq.ho_so.len()), ("Văn bản", self.so_van_ban())].into_iter().enumerate() {
                        job.append(&format!("{}{ten}: ", if i == 0 { "" } else { "; " }), 0.0, thuong.clone());
                        job.append(&so_nguyen(so), 0.0, dam.clone());
                    }
                }
                None if self.doc_nen.is_some() => job.append("Đang đọc file biên mục…", 0.0, thuong.clone()),
                None if self.mau.is_some() && self.du_lieu.is_none() => {
                    job.append("Đã chọn mẫu · chọn ", 0.0, thuong.clone());
                    job.append("File biên mục", 0.0, dam.clone());
                    job.append(" để ghép biến và sinh mục lục", 0.0, thuong.clone());
                }
                None if self.mau_chon.is_empty() && self.du_lieu.is_some() => {
                    job.append("Đã đọc ", 0.0, thuong.clone());
                    job.append(&so_nguyen(self.du_lieu.as_ref().map_or(0, |d| d.bang.dong.len())), 0.0, dam.clone());
                    job.append(" dòng dữ liệu · chọn ", 0.0, thuong.clone());
                    job.append("Mẫu mục lục", 0.0, dam.clone());
                    job.append(" để tiếp tục", 0.0, thuong.clone());
                }
                None => {}
            }
            if !job.text.is_empty() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                crate::giao_dien::bieu_tuong::ve(ui.painter(), r, crate::giao_dien::bieu_tuong::BieuTuong::ThongTin, CHU_PHU);
                ui.label(job);
            }
            self.nut_day(ui, cfg);
        });
    }

    /// Bên phải dòng đáy: ☐ Kèm PDF + nút Sinh mục lục / Dừng.
    fn nut_day(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(s) = &self.sinh {
                    if ui.add(nut_mau("Dừng", DO).min_size(egui::vec2(130.0, 28.0))).on_hover_text("Dừng sau hồ sơ đang làm").clicked() {
                        s.dung.store(true, Ordering::Relaxed);
                    }
                } else {
                    let bat = self.co_the_sinh();
                    let goi_y = if !self.co_du_lieu() { "Chọn file biên mục và mẫu trước".to_string() } else if let Some(l) = self.kq.loi.first() { l.clone() } else { format!("Ghi ra: {}", self.thu_muc_ra(cfg).display()) };
                    if ui.add_enabled(bat, nut_mau("Sinh mục lục", if bat { XANH_LA } else { NUT_TAT }).min_size(egui::vec2(130.0, 28.0))).on_disabled_hover_text(&goi_y).clicked() {
                        self.yeu_cau_sinh = true;
                    }
                }
                let mut pdf = false;
                ui.add_enabled(false, egui::Checkbox::new(&mut pdf, "Kèm PDF")).on_disabled_hover_text("Xuất PDF cần Word / LibreOffice — có ở bản sau");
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
        z.start_file(crate::chuc_nang::muc_luc::loi::docx::PART_CHINH, zip::write::SimpleFileOptions::default()).unwrap();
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
