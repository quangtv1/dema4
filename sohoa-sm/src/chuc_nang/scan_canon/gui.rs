//! Giao diện Scan Canon: màn đầu (máy, hồ sơ, lô chưa lưu, đã lưu gần đây) và màn quét trực tiếp
//! (lưới trang theo lần nạp giấy, đếm, tờ / phút, lỗi máy).
//!
//! Việc nặng (liệt kê máy, đọc lô tạm, xử lý ảnh trang, xoá lô) chạy ở luồng nền; giao diện chỉ nhận kết quả
//! qua kênh. Xem `core/` cho phần không dùng egui.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32};

use super::core::bi_mat::{self, KhoBiMat};
use super::core::gia;
use super::core::ho_so::{ChiaFile, HoSoQuet};
use super::core::luu_tru::{CauHinhLuuTru, LoaiLuuTru};
use super::core::lo::{self, Lo, LoaiMay, MucHoanTac, TomTatLo, TrangLo};
use super::core::may_quet::{so_tu_ten_tep, LoiQuet, Mat, MatTrang, MayQuet, Mau, ThietBi};
use super::core::s3::{self, KhachS3};
use super::core::sane::{self, MayQuetSane};
use super::core::tai_len::{self, KetQuaTaiLen, SuKienTaiLen, TaiLenNen, TienDoTaiLen};
use super::core::tien_trinh::{HanCho, PhienQuet, SuKien};
use super::core::trang::{xu_ly_trang, NguongTrang};
use super::core::twain::MayQuetTwain;
use super::core::xuat::{self, DA_DUNG, KetQuaXuat, SuKienXuat, TienDoXuat, XuatNen};
use crate::chung::cau_hinh::CauHinhScanCanon;
use crate::chung::license::{ChucNang, KiemTra, QuyetDinh};
use crate::chung::pdf::anh::Anh;
use crate::giao_dien::bo_chon::BoChon;
use crate::giao_dien::chu_de::{HO_FONT_DAM, MD_CHU, MD_CHU_PHU};
use crate::giao_dien::gan_day::MucGanDay;
use crate::giao_dien::hop_license::{HopLicense, KetQuaHop};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, NguonKho};
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::duyet::{HopDuyet, KetQuaDuyet};
use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
use crate::giao_dien::man_dau::{self, BamManDau};

mod d1;
mod duyet;
mod hop_luu;
pub(crate) mod luoi;
pub(crate) mod man_quet;
mod nut;
mod phong_to;
#[cfg(test)]
pub(crate) mod tests;

/// Tên nhãn nút ở màn đầu.
pub(crate) const NUT_QUET: &str = "Quét";

pub(crate) const VIEN: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe3);
pub(crate) const XANH_NUT: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);

pub(crate) fn font(co: f32, dam: bool) -> egui::FontId {
    let co = crate::giao_dien::chu_de::co(co);
    if dam { egui::FontId::new(co, egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

/// Máy quét trong lần liệt kê gần nhất.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DsMay {
    ChuaDo,
    DangDo,
    Co(Vec<ThietBi>),
    Loi(LoiQuet),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    TatCa,
    NghiTrang,
}

/// Kết quả lần "Kiểm tra kết nối" gần nhất của máy đang chọn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KetQuaKiemTra {
    /// Mã máy đã kiểm.
    pub ma: String,
    pub ket_qua: Result<(), LoiQuet>,
    /// "HH:MM" lúc có kết quả.
    pub gio: String,
}

/// Kết quả lần "Kiểm tra kết nối" gần nhất của nơi lưu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KetQuaKiemTraLuu {
    pub loai: LoaiLuuTru,
    /// `Ok(mô tả)` hoặc `Err(lý do)`.
    pub ket_qua: Result<String, String>,
    pub gio: String,
}

/// Hộp về kho đang mở trên màn Scan Canon.
pub(crate) enum HopKhoSc {
    DangNhap(HopDangNhap),
    /// Chọn kho, bucket, thư mục nhận bản tải lên (kho mã này).
    NoiLuu(HopDuyet),
}

/// Việc tải PDF lên đám mây đang chạy nền.
pub(crate) struct DangTaiLen {
    nen: TaiLenNen,
    tien_do: Option<TienDoTaiLen>,
    tong: usize,
    dich: String,
    /// Các file đã lên từ các lần thử trước (thử lại chỉ tải file lỗi).
    da_len_truoc: usize,
}

/// Kết quả tải lên còn file chưa lên, chờ người dùng thử lại hoặc đóng.
pub(crate) struct LoiTaiLen {
    ket_qua: KetQuaTaiLen,
    /// Số file đã lên (cộng cả các lần thử trước).
    da_len: usize,
    dich: String,
}

/// Lô chưa lưu của lần chạy trước, để hiện băng vàng ở màn đầu.
#[derive(Debug, Clone)]
pub(crate) struct LoChuaLuu {
    pub tom_tat: TomTatLo,
    pub so_to: usize,
    pub ho_so: String,
    /// Số lô chưa lưu khác.
    pub con_lai: usize,
}

/// Thống kê lượt quét hiện tại, để tính tờ / phút.
#[derive(Debug, Default, Clone, Copy)]
struct ThongKeLuot {
    dau: Option<Instant>,
    cuoi: Option<Instant>,
    so_trang: usize,
}

/// Hộp hỏi trước khi bỏ lô.
#[derive(Debug, Clone)]
pub(crate) struct HoiBo {
    pub thu_muc: PathBuf,
    pub so_trang: usize,
    /// Bỏ lô đang mở (màn quét) hay lô chưa lưu ở màn đầu.
    pub dang_mo: bool,
}

/// Việc xuất PDF đang chạy nền.
pub(crate) struct DangXuat {
    nen: XuatNen,
    tien_do: TienDoXuat,
    thu_muc: String,
}

/// Kết quả kiểm một mục: `None` = đang kiểm hoặc chưa kiểm.
type KetQuaKiemMuc = Option<Result<String, String>>;

pub struct ManScanCanon {
    may: Option<Arc<dyn MayQuet>>,
    ten_backend: &'static str,
    goc: PathBuf,
    pub(crate) license: Arc<KiemTra>,
    hop_license: Option<HopLicense>,
    ds_may: DsMay,
    nhan_ds_may: Option<Receiver<Result<Vec<ThietBi>, LoiQuet>>>,
    /// Đang kiểm tra kết nối ở luồng nền: (mã máy, nơi nhận kết quả).
    nhan_kiem_tra: Option<(String, Receiver<Result<(), LoiQuet>>)>,
    ket_qua_kiem_tra: Option<KetQuaKiemTra>,
    /// Máy + nơi lưu của lượt tự kiểm gần nhất; đổi thì kiểm lại cả hai.
    khoa_tu_kiem: Option<String>,
    /// Hộp "Chưa sẵn sàng quét" đang mở.
    hop_chua_san_sang: bool,
    duong_scanimage: Option<PathBuf>,
    ho_so: Vec<HoSoQuet>,
    ho_so_nguon: Option<String>,
    chon: usize,
    chon_doi: bool,
    nguong: NguongTrang,
    lo_chua_luu: Option<Vec<LoChuaLuu>>,
    nhan_lo_chua_luu: Option<Receiver<Vec<LoChuaLuu>>>,
    pub(crate) lo: Option<Lo>,
    phien: Option<PhienQuet>,
    da_bam_dung: bool,
    loi: Option<LoiQuet>,
    canh_bao: Option<String>,
    lan_nap: u32,
    luot: ThongKeLuot,
    hang_doi: usize,
    /// Ảnh nhỏ xám của trang, theo số thứ tự file.
    anh: HashMap<u32, Anh>,
    nhan_anh: Option<Receiver<(u32, Anh)>>,
    /// Giờ bắt đầu từng lần nạp ("14:04").
    gio_lan: HashMap<u32, String>,
    pub(crate) luoi: luoi::TrangThaiLuoi,
    chon_trang: BoChon,
    tab: Tab,
    co_anh: usize,
    phong_to: Option<phong_to::PhongTo>,
    hoi_bo: Option<HoiBo>,
    cho_trong: Option<u64>,
    thong_bao: Option<(String, Instant)>,
    /// Bấm Lưu ở màn quét: bước lưu PDF lấy cờ này (`take`).
    pub(crate) yeu_cau_luu: bool,
    /// Bấm "Tùy chỉnh…" / "Sửa hồ sơ…": cửa sổ chính mở Cấu hình › Scan Canon.
    pub mo_cau_hinh: bool,
    /// Bề cao hàng "Tùy chỉnh" ở màn đầu đo từ khung hình trước (cửa sổ hẹp thì các ô xuống dòng).
    pub(crate) cao_tuy_chinh: f32,
    /// Dòng "Gần đây" (thư mục đích vừa lưu).
    pub(crate) gan_nhat: Option<MucGanDay>,
    /// Nhãn B / C đã gán, để Ctrl+Z (tối đa 50 bước).
    hoan_tac: Vec<MucHoanTac>,
    hop_luu: Option<hop_luu::HopLuu>,
    /// Hộp hỏi: còn trang nghi trắng chưa duyệt.
    hoi_nghi: bool,
    xuat: Option<DangXuat>,
    hop_loi: Option<String>,
    /// Hết lượt lúc lưu: sau khi hộp license cho chạy thì lưu tiếp.
    cho_luu: bool,
    /// Lưu xong và hồ sơ bật "Chuyển sang Bóc tách": app lấy (`take`) thư mục và các PDF vừa ghi.
    pub mo_boc_tach: Option<(PathBuf, Vec<PathBuf>)>,
    /// Hồ sơ đổi thư mục / tiền tố / cách chia khi lưu: cần ghi lại vào cấu hình.
    ghi_ho_so: bool,
    /// Màn đầu đổi máy / độ phân giải / chất lượng / hai mặt / màu / thư mục: cần ghi lại danh sách hồ sơ vào cấu hình.
    ghi_ds_ho_so: bool,
    /// Nơi lưu PDF đang chọn và phần không bí mật của các đích đám mây.
    luu_tru: CauHinhLuuTru,
    luu_tru_nguon: Option<String>,
    ghi_luu_tru: bool,
    /// Kho bí mật giữ khoá truy cập của các kho đã đăng nhập.
    kho_bi_mat: Arc<dyn KhoBiMat>,
    /// Kho đã đăng nhập dùng chung cho cả ứng dụng (bản chép lấy từ cấu hình mỗi khung hình).
    kho_ds: Vec<KhoDangNhap>,
    /// Hộp đăng nhập kho / chọn nơi lưu trên kho đang mở.
    hop_kho: Option<HopKhoSc>,
    /// Việc chọn ở menu nơi lưu của hộp Lưu PDF (xử lý ở `ve`).
    viec_noi_luu: Option<LuaChonNoi>,
    nhan_kiem_tra_luu: Option<Receiver<Result<String, String>>>,
    ket_qua_kiem_tra_luu: Option<KetQuaKiemTraLuu>,
    chon_thu_muc: Option<Receiver<Option<PathBuf>>>,
    tai_len: Option<DangTaiLen>,
    /// Kết quả tải lên còn file lỗi (hộp "Thử lại tải lên").
    tai_len_loi: Option<LoiTaiLen>,
    /// Bóc tách chờ tải lên xong (dùng bản sao trên máy).
    cho_boc_tach: Option<(PathBuf, Vec<PathBuf>)>,
    /// Nghỉ giữa các lần thử lại tải lên (test đặt ngắn).
    nghi_thu_lai: Duration,
}

impl Default for ManScanCanon {
    fn default() -> Self {
        Self::moi_voi_license(KiemTra::mac_dinh())
    }
}

/// Backend theo hệ điều hành: TWAIN (Windows), SANE (macOS / Linux nếu hỗ trợ), máy giả khi chạy `--quet-gia`.
pub(crate) fn chon_may() -> (Option<Arc<dyn MayQuet>>, &'static str) {
    if let Some(g) = gia::may_demo() {
        return (Some(Arc::new(g)), "máy giả");
    }
    if cfg!(windows) {
        (Some(Arc::new(MayQuetTwain)), "TWAIN")
    } else if sane::ho_tro() {
        (Some(Arc::new(MayQuetSane::moi())), "SANE")
    } else {
        (None, "")
    }
}

/// Danh sách hồ sơ từ JSON của cấu hình (mảng đối tượng); rỗng hoặc hỏng thì dùng hồ sơ có sẵn.
pub(crate) fn doc_ds_ho_so(json: &str) -> Vec<HoSoQuet> {
    let ds: Vec<HoSoQuet> = serde_json::from_str::<Vec<serde_json::Value>>(json).unwrap_or_default().iter().filter_map(|v| HoSoQuet::doc_json(&v.to_string())).collect();
    if ds.is_empty() {
        ho_so_co_san()
    } else {
        ds
    }
}

pub(crate) fn ho_so_co_san() -> Vec<HoSoQuet> {
    vec![HoSoQuet::mac_dinh()]
}

/// Tên chế độ màu trên giao diện.
pub(crate) fn ten_mau(m: Mau) -> &'static str {
    match m {
        Mau::Mau => "Màu",
        Mau::DenTrang => "Đen trắng",
        Mau::Xam => "Xám",
    }
}

/// "Màu 300 dpi · 2 mặt".
pub(crate) fn ten_the(h: &HoSoQuet) -> String {
    format!("{} {} dpi · {}", ten_mau(h.mau), h.dpi, if h.mat == Mat::HaiMat { "2 mặt" } else { "1 mặt" })
}

/// Số thứ tự tờ của từng trang: trang "trước" mở tờ mới, trang "sau" cùng tờ với trang trước nó trong cùng lần nạp.
pub(crate) fn chi_so_to(trang: &[TrangLo]) -> Vec<u32> {
    let mut ra = Vec::with_capacity(trang.len());
    let (mut to, mut truoc): (u32, Option<(MatTrang, u32)>) = (0, None);
    for t in trang {
        let moi = t.mat == MatTrang::Truoc || truoc.is_none_or(|(m, lan)| lan != t.lan_nap || m == MatTrang::Sau);
        if moi {
            to += 1;
        }
        ra.push(to);
        truoc = Some((t.mat, t.lan_nap));
    }
    ra
}

/// Tờ nằm ở trang kế tiếp chưa nhận: cùng tờ nếu mặt sau của tờ cuối chưa tới, ngược lại tờ kế.
pub(crate) fn to_ke_tiep(trang: &[TrangLo]) -> u32 {
    match (trang.last(), chi_so_to(trang).last()) {
        (Some(t), Some(&to)) if t.mat == MatTrang::Truoc && trang.iter().any(|x| x.mat == MatTrang::Sau) => to,
        (_, Some(&to)) => to + 1,
        _ => 1,
    }
}

/// Giờ ("14:04") của thời điểm `t`.
fn gio_cua(t: std::time::SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t).format("%H:%M").to_string()
}

/// Quét 1 lô chưa lưu: đọc thư mục (luồng nền gọi).
fn doc_lo_chua_luu(goc: &std::path::Path) -> Vec<LoChuaLuu> {
    let ds = Lo::tim_lo_chua_luu(goc);
    let con_lai = ds.len().saturating_sub(1);
    ds.into_iter()
        .take(1)
        .map(|tom_tat| {
            let (so_to, ho_so) = match Lo::doc(&tom_tat.thu_muc) {
                Ok(lo) => (chi_so_to(&lo.trang).last().copied().unwrap_or(0) as usize, ten_the(&lo.ho_so)),
                Err(_) => (0, String::new()),
            };
            LoChuaLuu { tom_tat, so_to, ho_so, con_lai }
        })
        .collect()
}

impl ManScanCanon {
    /// Màn của app: backend theo hệ điều hành, lô tạm trong gốc dữ liệu của app, dùng chung license với các màn khác.
    pub fn moi_voi_license(license: Arc<KiemTra>) -> Self {
        let (may, ten) = chon_may();
        Self::moi(may, ten, crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), license)
    }

    pub(crate) fn moi(may: Option<Arc<dyn MayQuet>>, ten_backend: &'static str, goc: PathBuf, license: Arc<KiemTra>) -> Self {
        Self {
            may,
            ten_backend,
            goc,
            license,
            hop_license: None,
            ds_may: DsMay::ChuaDo,
            nhan_ds_may: None,
            nhan_kiem_tra: None,
            ket_qua_kiem_tra: None,
            khoa_tu_kiem: None,
            hop_chua_san_sang: false,
            duong_scanimage: if ten_backend == "SANE" { sane::tim_scanimage() } else { None },
            ho_so: ho_so_co_san(),
            ho_so_nguon: None,
            chon: 0,
            chon_doi: false,
            nguong: NguongTrang::default(),
            lo_chua_luu: None,
            nhan_lo_chua_luu: None,
            lo: None,
            phien: None,
            da_bam_dung: false,
            loi: None,
            canh_bao: None,
            lan_nap: 1,
            luot: ThongKeLuot::default(),
            hang_doi: 0,
            anh: HashMap::new(),
            nhan_anh: None,
            gio_lan: HashMap::new(),
            luoi: Default::default(),
            chon_trang: BoChon::default(),
            tab: Tab::TatCa,
            co_anh: luoi::CO_MAC_DINH,
            phong_to: None,
            hoi_bo: None,
            cho_trong: None,
            thong_bao: None,
            yeu_cau_luu: false,
            mo_cau_hinh: false,
            cao_tuy_chinh: 0.0,
            gan_nhat: None,
            hoan_tac: Vec::new(),
            hop_luu: None,
            hoi_nghi: false,
            xuat: None,
            hop_loi: None,
            cho_luu: false,
            mo_boc_tach: None,
            ghi_ho_so: false,
            ghi_ds_ho_so: false,
            luu_tru: CauHinhLuuTru::default(),
            luu_tru_nguon: None,
            ghi_luu_tru: false,
            kho_bi_mat: bi_mat::kho_he_thong(),
            kho_ds: Vec::new(),
            hop_kho: None,
            viec_noi_luu: None,
            nhan_kiem_tra_luu: None,
            ket_qua_kiem_tra_luu: None,
            chon_thu_muc: None,
            tai_len: None,
            tai_len_loi: None,
            cho_boc_tach: None,
            nghi_thu_lai: s3::NGHI_THU_LAI,
        }
    }

    /// Không có lô đang mở và không đang quét: hiện màn đầu.
    pub(crate) fn man_dau(&self) -> bool {
        self.lo.is_none() && self.phien.is_none()
    }

    /// Đang quét (khoá chuyển màn, hỏi khi đóng app). Lô chưa lưu mà không quét thì an toàn: trang nằm trên đĩa.
    pub fn dang_ban(&self) -> bool {
        self.phien.is_some() || self.xuat.is_some() || self.tai_len.is_some()
    }

    /// Dòng "Gần đây" của màn (thư mục đích vừa lưu).
    pub fn muc_gan_day(&self) -> Option<MucGanDay> {
        self.gan_nhat.clone()
    }

    /// Máy thấy ở lần liệt kê gần nhất (cho ô Máy trong Cấu hình).
    pub fn thiet_bi(&self) -> Vec<ThietBi> {
        match &self.ds_may {
            DsMay::Co(ds) => ds.clone(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn chon_ho_so(&self) -> usize {
        self.chon
    }

    /// Chọn hồ sơ khác làm hồ sơ đang dùng; `ve` báo cấu hình đổi để nơi gọi ghi lại vị trí đã chọn.
    pub(crate) fn chon_ho_so_khac(&mut self, i: usize) {
        if i >= self.ho_so.len() || i == self.chon {
            return;
        }
        // Hồ sơ nhắm máy khác thì kết quả kiểm tra kết nối của máy cũ không còn đúng
        if self.ho_so[i].thiet_bi != self.ho_so[self.chon.min(self.ho_so.len() - 1)].thiet_bi {
            self.ket_qua_kiem_tra = None;
        }
        self.chon = i;
        self.chon_doi = true;
    }

    pub(crate) fn bao(&mut self, chu: impl Into<String>) {
        self.thong_bao = Some((chu.into(), Instant::now()));
    }

    /// Vẽ cả màn. Trả về `true` khi cấu hình đổi (chọn hồ sơ khác, hoặc lưu đổi thư mục / tiền tố của hồ sơ) để nơi
    /// gọi ghi lại.
    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhScanCanon, kho: &mut Vec<KhoDangNhap>) -> bool {
        let ctx = ui.ctx().clone();
        self.kho_ds.clone_from(kho);
        self.dong_bo_cau_hinh(cfg);
        if self.may.is_some() && self.ds_may == DsMay::ChuaDo {
            self.tim_may(&ctx);
        }
        if self.lo_chua_luu.is_none() && self.nhan_lo_chua_luu.is_none() {
            self.tai_lo_chua_luu(&ctx);
        }
        self.nhan_nen(&ctx);
        self.nhan_xuat(&ctx);
        self.nhan_tai_len(&ctx);
        if std::mem::take(&mut self.yeu_cau_luu) {
            self.mo_luu();
        }
        if self.man_dau() {
            self.ve_man_dau(ui);
        } else {
            self.ve_man_quet(ui);
        }
        self.ve_hop(&ctx);
        self.ve_hop_luu(&ctx);
        self.ve_hop_tai_len(&ctx);
        self.xu_ly_viec_noi_luu();
        self.ve_hop_kho(&ctx, kho);
        self.ve_thong_bao(&ctx);
        if let Some(lo) = &mut self.lo {
            // Nhãn đổi liên tục (ghi tối đa 1 lần / giây): còn thay đổi chưa ghi thì hẹn khung hình sau để ghi nốt
            if lo.con_cho_ghi() {
                if let Err(e) = lo.ghi_neu_can(Instant::now(), false) {
                    self.canh_bao = Some(format!("Không ghi được thông tin lô tạm: {e}"));
                }
                ctx.request_repaint_after(Duration::from_millis(1100));
            }
        }
        if std::mem::take(&mut self.ghi_luu_tru) {
            let j = self.luu_tru.ghi_json();
            cfg.luu_tru_json = j.clone();
            self.luu_tru_nguon = Some(j);
            self.chon_doi = true;
        }
        if std::mem::take(&mut self.ghi_ds_ho_so) {
            if let Ok(j) = serde_json::to_string(&self.ho_so) {
                cfg.ho_so_json = j.clone();
                self.ho_so_nguon = Some(j);
            }
            self.chon_doi = true;
        }
        if std::mem::take(&mut self.ghi_ho_so) {
            self.chep_ho_so_vao_cau_hinh(cfg);
            self.chon_doi = true;
        }
        std::mem::take(&mut self.chon_doi)
    }

    /// Hồ sơ của lô vừa lưu nhớ thư mục, tiền tố, cách chia và ô Bóc tách vào danh sách hồ sơ trong cấu hình.
    fn chep_ho_so_vao_cau_hinh(&mut self, cfg: &mut CauHinhScanCanon) {
        let Some(lo) = &self.lo else { return };
        let ten = lo.ho_so.ten.clone();
        let Some(h) = self.ho_so.iter_mut().find(|h| h.ten == ten) else { return };
        (h.tien_to, h.chia, h.mo_boc_tach) = (lo.ho_so.tien_to.clone(), lo.ho_so.chia, lo.ho_so.mo_boc_tach);
        if let Ok(j) = serde_json::to_string(&self.ho_so) {
            cfg.ho_so_json = j.clone();
            self.ho_so_nguon = Some(j);
        }
    }

    fn dong_bo_cau_hinh(&mut self, cfg: &CauHinhScanCanon) {
        self.nguong = NguongTrang { trang: cfg.nguong_trang / 100.0, nghi: cfg.nguong_nghi / 100.0 };
        if self.ho_so_nguon.as_deref() != Some(cfg.ho_so_json.as_str()) {
            self.ho_so = doc_ds_ho_so(&cfg.ho_so_json);
            self.ho_so_nguon = Some(cfg.ho_so_json.clone());
            self.chon = cfg.ho_so_chon.min(self.ho_so.len() - 1);
        }
        if self.luu_tru_nguon.as_deref() != Some(cfg.luu_tru_json.as_str()) {
            self.luu_tru = CauHinhLuuTru::doc_json(&cfg.luu_tru_json);
            self.luu_tru_nguon = Some(cfg.luu_tru_json.clone());
            // Cấu hình cũ chưa có thư mục ở nơi lưu: lấy thư mục của hồ sơ cũ rồi ghi lại vào cấu hình
            let cu = self.ho_so_chon().thu_muc_dich.clone();
            if self.luu_tru.nhan_thu_muc_cu(&cu, &super::core::ho_so::thu_muc_desktop()) {
                self.ghi_luu_tru = true;
            }
        }
    }

    // ---- Việc nền ----

    /// Liệt kê máy ở luồng nền (TWAIN mở DSM tốn khoảng 1 giây).
    pub(crate) fn tim_may(&mut self, ctx: &egui::Context) {
        let Some(may) = self.may.clone() else { return };
        let (gui, nhan) = channel();
        self.nhan_ds_may = Some(nhan);
        self.ds_may = DsMay::DangDo;
        self.ket_qua_kiem_tra = None;
        self.khoa_tu_kiem = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(may.liet_ke());
            ctx.request_repaint();
        });
    }

    /// Chọn máy cho hồ sơ đang chọn; ghi lại vào cấu hình ở khung hình này.
    pub(crate) fn chon_may_cho_ho_so(&mut self, ma: &str) {
        let Some(h) = self.ho_so.get_mut(self.chon) else { return };
        if h.thiet_bi == ma {
            return;
        }
        h.thiet_bi = ma.to_string();
        self.ghi_ds_ho_so = true;
        self.ket_qua_kiem_tra = None;
    }

    /// Hồ sơ đang chọn (các ô Tùy chỉnh ở màn đầu sửa trực tiếp hồ sơ này).
    pub(crate) fn ho_so_chon(&self) -> &HoSoQuet {
        &self.ho_so[self.chon.min(self.ho_so.len() - 1)]
    }

    /// Sửa hồ sơ đang chọn và ghi lại vào cấu hình ở khung hình này.
    fn sua_ho_so(&mut self, sua: impl FnOnce(&mut HoSoQuet)) {
        let i = self.chon.min(self.ho_so.len() - 1);
        let truoc = self.ho_so[i].clone();
        sua(&mut self.ho_so[i]);
        if self.ho_so[i] != truoc {
            self.ghi_ds_ho_so = true;
        }
    }

    /// Máy đang chọn có quét hai mặt không (`None` = backend chưa biết, coi như có).
    pub(crate) fn may_hai_mat(&self) -> Option<bool> {
        let (may, tb) = (self.may.as_ref()?, self.thiet_bi_chon()?);
        may.ho_tro_hai_mat(&tb)
    }

    /// Máy đang chọn quét được khổ A3 (297 × 420 mm) không (`None`/chưa biết giới hạn: coi như được).
    pub(crate) fn ho_tro_a3(&self) -> bool {
        let (Some(may), Some(tb)) = (self.may.as_ref(), self.thiet_bi_chon()) else { return true };
        may.kho_toi_da_mm(&tb).is_none_or(|(r, c)| r >= 297.0 && c >= 420.0)
    }

    /// Đặt thư mục ghi PDF ở máy (một giá trị chung cho màn đầu, hộp Lưu và Cấu hình); ghi vào cấu hình ở khung hình này.
    pub(crate) fn dat_thu_muc_luu(&mut self, thu_muc: String) {
        if self.luu_tru.thu_muc != thu_muc {
            self.luu_tru.thu_muc = thu_muc;
            self.ghi_luu_tru = true;
        }
    }

    /// Chọn nơi lưu là Ổ cứng; đổi đích thì bỏ kết quả kiểm tra của đích cũ.
    pub(crate) fn chon_o_cung(&mut self) {
        if self.luu_tru.loai != LoaiLuuTru::OCung {
            self.luu_tru.loai = LoaiLuuTru::OCung;
            self.ghi_luu_tru = true;
            self.ket_qua_kiem_tra_luu = None;
        }
    }

    /// Kho đã đăng nhập đang là nơi tải lên (`None` = Ổ cứng, hoặc kho đã đăng xuất).
    pub(crate) fn kho_dang_chon(&self) -> Option<&KhoDangNhap> {
        if self.luu_tru.loai == LoaiLuuTru::OCung {
            return None;
        }
        self.kho_ds.iter().find(|k| k.ma == self.luu_tru.kho_ma)
    }

    /// Tên nơi tải lên để báo người dùng: tên kho, hoặc "Kho đám mây" khi kho đã đăng xuất.
    fn ten_noi_luu(&self) -> String {
        self.kho_dang_chon().map_or_else(|| "Kho đám mây".to_string(), |k| k.ten.clone())
    }

    /// `s3://bucket/thư-mục` của nơi tải lên; `None` khi lưu ở Ổ cứng hoặc kho đã đăng xuất.
    pub(crate) fn duong_dan_noi_luu(&self) -> Option<String> {
        let k = self.kho_dang_chon()?;
        (!self.luu_tru.vi_tri.bucket.trim().is_empty()).then(|| k.duong_dan(&self.luu_tru.vi_tri))
    }

    /// Chọn kho `ma` làm nơi lưu: mở hộp chọn bucket / thư mục (vào đúng chỗ đã lưu lần trước nếu cùng kho).
    pub(crate) fn chon_kho_luu(&mut self, ma: &str) {
        let vi_tri = (self.luu_tru.kho_ma == ma).then(|| self.luu_tru.vi_tri.clone());
        match kho_dam_may::mo_hop_cho_kho(&*self.kho_bi_mat, &self.kho_ds, ma, vi_tri) {
            Some(kho_dam_may::HopChoKho::NoiLuu(h)) => self.hop_kho = Some(HopKhoSc::NoiLuu(h)),
            Some(kho_dam_may::HopChoKho::KetNoi(h)) => self.hop_kho = Some(HopKhoSc::DangNhap(h)),
            None => {}
        }
    }

    pub(crate) fn mo_dang_nhap_kho(&mut self) {
        if self.hop_kho.is_none() {
            self.hop_kho = Some(HopKhoSc::DangNhap(HopDangNhap::moi()));
        }
    }

    /// Xử lý việc chọn ở menu nơi lưu của hộp Lưu PDF.
    fn xu_ly_viec_noi_luu(&mut self) {
        match self.viec_noi_luu.take() {
            Some(LuaChonNoi::MucDau) => self.chon_o_cung(),
            Some(LuaChonNoi::Kho(ma)) => self.chon_kho_luu(&ma),
            Some(LuaChonNoi::DangNhap) => self.mo_dang_nhap_kho(),
            None => {}
        }
    }

    /// Nơi lưu mới đã chọn và ghi thử được: đặt kho, bucket, thư mục.
    fn ap_noi_luu_kho(&mut self, n: NguonKho) {
        let Some(loai) = self.kho_ds.iter().find(|k| k.ma == n.ma_kho).map(|k| k.loai) else { return };
        self.luu_tru.loai = loai;
        self.luu_tru.vi_tri = n.vi_tri();
        self.luu_tru.kho_ma = n.ma_kho;
        self.ghi_luu_tru = true;
        self.ket_qua_kiem_tra_luu = None;
    }

    /// Vẽ hộp về kho đang mở. Đăng nhập thành công thì thêm kho vào danh sách chung `kho` (cấu hình đổi).
    fn ve_hop_kho(&mut self, ctx: &egui::Context, kho: &mut Vec<KhoDangNhap>) {
        let Some(hop) = self.hop_kho.take() else { return };
        let tiep = match hop {
            HopKhoSc::DangNhap(mut h) => {
                let bm = Arc::clone(&self.kho_bi_mat);
                match h.ve(ctx, &bm, kho) {
                    KetQuaDangNhap::Mo => Some(HopKhoSc::DangNhap(h)),
                    KetQuaDangNhap::Huy | KetQuaDangNhap::Xong => None,
                    KetQuaDangNhap::DaLuu(k) => {
                        match kho.iter_mut().find(|x| x.ma == k.ma) {
                            Some(x) => *x = k,
                            None => kho.push(k),
                        }
                        self.kho_ds.clone_from(kho);
                        self.chon_doi = true;
                        Some(HopKhoSc::DangNhap(h))
                    }
                    // "Duyệt kho…" sau khi đăng nhập: chọn luôn thư mục lưu trên kho đó
                    KetQuaDangNhap::Duyet(ma) => {
                        self.chon_kho_luu(&ma);
                        self.hop_kho.take()
                    }
                }
            }
            HopKhoSc::NoiLuu(mut h) => match h.ve(ctx) {
                KetQuaDuyet::Mo => Some(HopKhoSc::NoiLuu(h)),
                KetQuaDuyet::NoiLuu(n) => {
                    self.ap_noi_luu_kho(n);
                    None
                }
                KetQuaDuyet::Huy | KetQuaDuyet::Chon(_) => None,
            },
        };
        if self.hop_kho.is_none() {
            self.hop_kho = tiep;
        }
    }

    /// Hộp về kho đang mở: "dang_nhap", "noi_luu" hoặc "" (cho test giao diện).
    #[cfg(test)]
    pub(crate) fn ten_hop_kho(&self) -> &'static str {
        match &self.hop_kho {
            Some(HopKhoSc::DangNhap(_)) => "dang_nhap",
            Some(HopKhoSc::NoiLuu(_)) => "noi_luu",
            None => "",
        }
    }

    pub(crate) fn dang_kiem_tra(&self) -> bool {
        self.nhan_kiem_tra.is_some()
    }

    /// Kiểm tra thật kết nối tới máy đang chọn ở luồng nền (mở phiên với driver rồi đóng, không quét giấy).
    pub(crate) fn kiem_tra_ket_noi(&mut self, ctx: &egui::Context) {
        let (Some(may), Some(tb)) = (self.may.clone(), self.thiet_bi_chon()) else { return };
        if self.dang_kiem_tra() || !matches!(self.ds_may, DsMay::Co(_)) {
            return;
        }
        let (gui, nhan) = channel();
        self.nhan_kiem_tra = Some((tb.ma.clone(), nhan));
        self.ket_qua_kiem_tra = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(may.kiem_tra_ket_noi(&tb));
            ctx.request_repaint();
        });
    }


    pub(crate) fn dang_kiem_tra_luu(&self) -> bool {
        self.nhan_kiem_tra_luu.is_some()
    }

    /// Máy khách S3 theo kho và thư mục đang chọn, với khoá đọc từ kho bí mật. Chưa đủ cấu hình / khoá thì báo lý do.
    fn khach_s3(&self, kiem_tra: bool) -> Result<KhachS3, s3::LoiS3> {
        if self.luu_tru.loai == LoaiLuuTru::OCung {
            return Err(s3::LoiS3::CauHinh("Ổ cứng không tải lên đám mây.".into()));
        }
        let Some(kho) = self.kho_dang_chon() else {
            return Err(s3::LoiS3::CauHinh("Kho đã chọn không còn trong danh sách kho đã đăng nhập: chọn lại nơi lưu.".into()));
        };
        if self.luu_tru.vi_tri.bucket.trim().is_empty() {
            return Err(s3::LoiS3::CauHinh("Chưa chọn bucket và thư mục lưu trên kho.".into()));
        }
        let Some(k) = kdn::doc_khoa(&*self.kho_bi_mat, kho) else {
            return Err(s3::LoiS3::CauHinh(format!("Chưa có khoá truy cập của kho {}: đăng nhập lại ở Cấu hình › Kho đám mây.", kho.ten)));
        };
        KhachS3::tu_cau_hinh(kho.loai, &kho.dich(&self.luu_tru.vi_tri), &k, kiem_tra)
    }

    /// Kiểm tra nơi lưu đang chọn ở luồng nền: ổ cứng = thư mục có và ghi được; đám mây = ghi rồi xoá một file thử nhỏ.
    pub(crate) fn kiem_tra_noi_luu(&mut self, ctx: &egui::Context) {
        if self.dang_kiem_tra_luu() {
            return;
        }
        let loai = self.luu_tru.loai;
        self.ket_qua_kiem_tra_luu = None;
        let (gui, nhan) = channel();
        let ctx = ctx.clone();
        if loai == LoaiLuuTru::OCung {
            let thu_muc = self.luu_tru.thu_muc.clone();
            self.nhan_kiem_tra_luu = Some(nhan);
            std::thread::spawn(move || {
                let _ = gui.send(kiem_tra_thu_muc(&thu_muc));
                ctx.request_repaint();
            });
            return;
        }
        match self.khach_s3(true) {
            Ok(khach) => {
                self.nhan_kiem_tra_luu = Some(nhan);
                std::thread::spawn(move || {
                    let _ = gui.send(khach.kiem_tra().map(|m| format!("ghi được vào {m}")).map_err(|e| e.chu()));
                    ctx.request_repaint();
                });
            }
            Err(e) => self.ket_qua_kiem_tra_luu = Some(KetQuaKiemTraLuu { loai, ket_qua: Err(e.chu()), gio: gio_cua(std::time::SystemTime::now()) }),
        }
    }

    /// Kết quả kiểm tra của đích đang chọn: (màu, chữ) cho dòng bên phải nút.
    pub(crate) fn ket_qua_kiem_tra_luu_hien(&self) -> Option<(Color32, String)> {
        let kq = self.ket_qua_kiem_tra_luu.as_ref().filter(|k| k.loai == self.luu_tru.loai)?;
        Some(match &kq.ket_qua {
            Ok(m) => (d1::XANH_LA, format!("Kết nối tốt · {m} · {}", kq.gio)),
            Err(e) => (d1::DO, e.clone()),
        })
    }

    /// Mở hộp chọn thư mục lưu PDF của hồ sơ đang chọn (ổ cứng).
    pub(crate) fn chon_thu_muc_luu(&mut self, ctx: &egui::Context) {
        if self.chon_thu_muc.is_none() {
            self.chon_thu_muc = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.luu_tru.thu_muc, ctx));
        }
    }

    /// Tải các PDF đã ghi ở máy lên đích đám mây đang chọn (luồng nền). Không dựng được máy khách thì hiện ngay
    /// danh sách "chưa lên" để thử lại sau khi sửa cấu hình.
    fn bat_dau_tai_len(&mut self, tep: Vec<PathBuf>, da_len: usize, ctx: &egui::Context) {
        let ten = self.ten_noi_luu();
        match self.khach_s3(false) {
            Ok(khach) => {
                let dich = format!("{ten} · {}", khach.mo_ta());
                let ctx2 = ctx.clone();
                let nen = tai_len::tai_len_nen(khach, tep.clone(), self.nghi_thu_lai, Arc::new(move || ctx2.request_repaint()));
                self.tai_len = Some(DangTaiLen { nen, tien_do: None, tong: tep.len(), dich, da_len_truoc: da_len });
            }
            Err(e) => {
                let ly_do = e.chu();
                let ket_qua = KetQuaTaiLen { that_bai: tep.into_iter().map(|p| (p, ly_do.clone())).collect(), ..Default::default() };
                self.tai_len_loi = Some(LoiTaiLen { ket_qua, da_len, dich: ten });
            }
        }
    }

    fn nhan_tai_len(&mut self, ctx: &egui::Context) {
        let Some(t) = &mut self.tai_len else { return };
        let mut ket = None;
        for sk in t.nen.nhan.try_iter() {
            match sk {
                SuKienTaiLen::TienDo(x) => t.tien_do = Some(x),
                SuKienTaiLen::Xong(k) => ket = Some(k),
            }
        }
        let Some(kq) = ket else {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        };
        let Some(dang) = self.tai_len.take() else { return };
        let da_len = dang.da_len_truoc + kq.da_len.len();
        if kq.tron_ven() {
            self.bao(format!("Đã tải {da_len} PDF lên {}", dang.dich));
            self.nha_boc_tach();
        } else {
            self.tai_len_loi = Some(LoiTaiLen { ket_qua: kq, da_len, dich: dang.dich });
        }
    }

    /// Bóc tách chờ tải lên (dùng bản sao trên máy): tải xong hoặc đóng hộp lỗi thì cho app lấy.
    fn nha_boc_tach(&mut self) {
        if let Some(x) = self.cho_boc_tach.take() {
            self.mo_boc_tach = Some(x);
        }
    }

    fn ve_hop_tai_len(&mut self, ctx: &egui::Context) {
        use crate::giao_dien::khung_hop as kh;
        if let Some(t) = &self.tai_len {
            let (xong, tong) = t.tien_do.as_ref().map_or((0, t.tong), |x| (x.xong, x.tong));
            let dang = t.tien_do.as_ref().map(|x| x.dang_gui.clone()).unwrap_or_default();
            let dich = t.dich.clone();
            let mut dung = false;
            kh::hop(ctx, "sc_dang_tai_len", 420.0, "Đang tải lên", |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(egui::RichText::new(format!("Đã tải {xong} / {tong} PDF lên {dich}")).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU));
                    ui.add(egui::ProgressBar::new(if tong == 0 { 0.0 } else { xong as f32 / tong as f32 }).desired_height(8.0));
                    if !dang.is_empty() {
                        ui.label(egui::RichText::new(format!("Đang gửi {dang}")).size(crate::giao_dien::chu_de::co(11.5)).color(crate::giao_dien::chu_de::MD_CHU_PHU));
                    }
                    ui.label(egui::RichText::new("PDF đã lưu trên máy; dừng hay lỗi mạng không làm mất file.").size(crate::giao_dien::chu_de::co(11.5)).color(crate::giao_dien::chu_de::MD_CHU_PHU));
                });
                kh::chan(ui, |ui| {
                    if ui.add(kh::nut_chan("Dừng tải lên")).clicked() {
                        dung = true;
                    }
                });
            });
            if dung {
                t.nen.huy();
            }
        }
        if let Some(l) = &self.tai_len_loi {
            let (can_lai, tom_tat) = (l.ket_qua.can_tai_lai().len(), l.ket_qua.that_bai.iter().take(6).map(|(p, e)| format!("{} — {e}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())).collect::<Vec<_>>());
            let them = l.ket_qua.that_bai.len().saturating_sub(tom_tat.len());
            let tieu_de = if l.ket_qua.bi_dung { "Đã dừng tải lên" } else { "Chưa tải lên được" };
            let (da_len, dich, chua_thu) = (l.da_len, l.dich.clone(), l.ket_qua.chua_thu.len());
            let mut quyet = None;
            let ph = kh::hop(ctx, "sc_hop_tai_len_loi", 520.0, tieu_de, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add(egui::Label::new(egui::RichText::new(format!("Đã tải {da_len} PDF lên {dich}; còn {can_lai} PDF chưa lên. Các PDF vẫn nằm an toàn trên máy.")).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)).wrap());
                    for dong in &tom_tat {
                        ui.add(egui::Label::new(egui::RichText::new(dong).size(crate::giao_dien::chu_de::co(12.0)).color(d1::DO)).wrap());
                    }
                    if them > 0 {
                        ui.label(egui::RichText::new(format!("… và {them} file lỗi khác")).size(crate::giao_dien::chu_de::co(12.0)).color(crate::giao_dien::chu_de::MD_CHU_PHU));
                    }
                    if chua_thu > 0 {
                        ui.label(egui::RichText::new(format!("{chua_thu} file chưa được thử")).size(crate::giao_dien::chu_de::co(12.0)).color(crate::giao_dien::chu_de::MD_CHU_PHU));
                    }
                });
                kh::chan(ui, |ui| {
                    if ui.add(kh::nut_chan_mau("Thử lại tải lên", crate::giao_dien::chu_de::MD_XANH)).clicked() {
                        quyet = Some(true);
                    }
                    if ui.add(kh::nut_chan("Đóng")).clicked() {
                        quyet = Some(false);
                    }
                });
            });
            if ph.should_close() && quyet.is_none() {
                quyet = Some(false);
            }
            match quyet {
                Some(true) => {
                    if let Some(l) = self.tai_len_loi.take() {
                        let tep = l.ket_qua.can_tai_lai();
                        self.bat_dau_tai_len(tep, l.da_len, ctx);
                    }
                }
                Some(false) => {
                    self.tai_len_loi = None;
                    self.nha_boc_tach();
                }
                None => {}
            }
        }
    }

    fn tai_lo_chua_luu(&mut self, ctx: &egui::Context) {
        let (gui, nhan) = channel();
        self.nhan_lo_chua_luu = Some(nhan);
        let (goc, ctx) = (self.goc.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = gui.send(doc_lo_chua_luu(&goc));
            ctx.request_repaint();
        });
    }

    /// Nhận kết quả các luồng nền và sự kiện của lượt quét.
    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.nhan_ds_may {
            match n.try_recv() {
                Ok(kq) => {
                    self.nhan_ds_may = None;
                    self.ds_may = match kq {
                        Ok(ds) if ds.is_empty() => DsMay::Loi(LoiQuet::KhongThayMay),
                        Ok(ds) => DsMay::Co(ds),
                        Err(e) => DsMay::Loi(e),
                    };
                    // Thấy máy lại sau lỗi kết nối: bỏ băng đỏ để quét tiếp
                    if matches!(self.ds_may, DsMay::Co(_)) && self.loi.as_ref().is_some_and(la_loi_ket_noi) {
                        self.loi = None;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.nhan_ds_may = None;
                    self.ds_may = DsMay::Loi(LoiQuet::Khac("không liệt kê được máy quét".into()));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((ma, n)) = &self.nhan_kiem_tra {
            let kq = match n.try_recv() {
                Ok(kq) => Some(kq),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(LoiQuet::Khac("không kiểm tra được kết nối".into()))),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            };
            if let Some(ket_qua) = kq {
                let ma = ma.clone();
                self.nhan_kiem_tra = None;
                // Máy trả lời được thì băng đỏ "mất kết nối" của lượt trước không còn đúng
                if ket_qua.is_ok() && self.loi.as_ref().is_some_and(la_loi_ket_noi) {
                    self.loi = None;
                }
                self.ket_qua_kiem_tra = Some(KetQuaKiemTra { ma, ket_qua, gio: gio_cua(std::time::SystemTime::now()) });
            }
        }
        if let Some(n) = &self.nhan_kiem_tra_luu {
            let kq = match n.try_recv() {
                Ok(kq) => Some(kq),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("không kiểm tra được nơi lưu".to_string())),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            };
            if let Some(ket_qua) = kq {
                self.nhan_kiem_tra_luu = None;
                self.ket_qua_kiem_tra_luu = Some(KetQuaKiemTraLuu { loai: self.luu_tru.loai, ket_qua, gio: gio_cua(std::time::SystemTime::now()) });
            }
        }
        if let Some(n) = &self.chon_thu_muc {
            match n.try_recv() {
                Ok(p) => {
                    self.chon_thu_muc = None;
                    if let Some(p) = p {
                        self.dat_thu_muc_luu(p.display().to_string());
                        self.ket_qua_kiem_tra_luu = None;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.chon_thu_muc = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }
        if let Some(n) = &self.nhan_lo_chua_luu {
            if let Ok(ds) = n.try_recv() {
                self.nhan_lo_chua_luu = None;
                self.lo_chua_luu = Some(ds);
            }
        }
        if let Some(n) = &self.nhan_anh {
            let moi: Vec<(u32, Anh)> = n.try_iter().take(128).collect();
            for (so, a) in moi {
                self.anh.insert(so, a);
            }
        }
        if let Some(p) = &mut self.phong_to {
            p.nhan(ctx);
        }
        self.nhan_su_kien(ctx);
        if self.phien.is_some() {
            // Cập nhật tờ / phút và chấm nháy
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn nhan_su_kien(&mut self, _ctx: &egui::Context) {
        let Some(p) = &self.phien else { return };
        let sk: Vec<SuKien> = p.nhan.try_iter().collect();
        if sk.is_empty() {
            return;
        }
        let mut ket_thuc = false;
        for s in sk {
            match s {
                SuKien::Trang { so, tep, mat, ket_qua } => self.them_trang(so, &tep, mat, ket_qua),
                SuKien::HangDoi(n) => self.hang_doi = n,
                SuKien::CanhBao(c) => self.canh_bao = Some(c),
                SuKien::Loi(l) => {
                    self.loi = Some(l);
                    ket_thuc = true;
                }
                SuKien::Xong => ket_thuc = true,
            }
        }
        if ket_thuc {
            self.phien = None;
            self.da_bam_dung = false;
            self.hang_doi = 0;
        }
        if let Some(lo) = &mut self.lo {
            if let Err(e) = lo.ghi_neu_can(Instant::now(), ket_thuc) {
                self.canh_bao = Some(format!("Không ghi được thông tin lô tạm: {e}"));
            }
        }
    }

    fn them_trang(&mut self, so: u32, tep: &std::path::Path, mat: MatTrang, ket_qua: Result<super::core::trang::KetQuaTrang, String>) {
        let Some(lo) = &mut self.lo else { return };
        let ten = tep.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if lo.trang.iter().any(|t| t.tep == ten) {
            return;
        }
        // Trang đã nằm trên đĩa dù ảnh nhỏ lỗi: vẫn giữ (loại nội dung) để không mất trang
        let (loai, anh) = match ket_qua {
            Ok(kq) => (LoaiMay::from(kq.loai), Some(kq.anh_nho)),
            Err(e) => {
                self.canh_bao = Some(format!("Không xử lý được ảnh trang {so}: {e}"));
                (LoaiMay::NoiDung, None)
            }
        };
        lo.them_trang(TrangLo::moi(ten, mat, loai, self.lan_nap));
        // Trang xử lý xong lệch thứ tự: xếp lại theo số file
        if lo.trang.len() > 1 && lo.trang[lo.trang.len() - 2].tep > lo.trang[lo.trang.len() - 1].tep {
            lo.trang.sort_by(|a, b| a.tep.cmp(&b.tep));
        }
        if let Some(a) = anh {
            self.anh.insert(so, a);
        }
        let bay_gio = Instant::now();
        self.luot.dau.get_or_insert(bay_gio);
        self.luot.cuoi = Some(bay_gio);
        self.luot.so_trang += 1;
    }

    /// Ảnh nhỏ của các trang chưa có (lô mở lại từ đĩa) tính ở luồng nền.
    fn nap_anh_lo_nen(&mut self, ctx: &egui::Context) {
        let Some(lo) = &self.lo else { return };
        let viec: Vec<(u32, PathBuf)> = lo.trang.iter().filter_map(|t| Some((so_tu_ten_tep(&t.tep)?, lo.duong_dan_trang(t)))).filter(|(so, _)| !self.anh.contains_key(so)).collect();
        if viec.is_empty() {
            return;
        }
        let (dpi, nguong, ctx) = (lo.ho_so.dpi, self.nguong, ctx.clone());
        let (gui, nhan) = channel();
        self.nhan_anh = Some(nhan);
        std::thread::spawn(move || {
            use rayon::prelude::*;
            let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(2).build() else { return };
            pool.install(|| {
                viec.par_iter().for_each_with(gui, |g, (so, p)| {
                    if let Ok(kq) = xu_ly_trang(p, dpi, nguong) {
                        let _ = g.send((*so, kq.anh_nho));
                        ctx.request_repaint();
                    }
                });
            });
        });
    }

    // ---- Việc người dùng ----

    fn thiet_bi_chon(&self) -> Option<ThietBi> {
        let DsMay::Co(ds) = &self.ds_may else { return None };
        let ma = self.ho_so.get(self.chon).map(|h| h.thiet_bi.as_str()).unwrap_or_default();
        ds.iter().find(|t| !ma.is_empty() && t.ma == ma).or_else(|| ds.first()).cloned()
    }

    /// Mã máy đang chọn (theo hồ sơ, rơi về máy đầu danh sách).
    pub(crate) fn thiet_bi_chon_ma(&self) -> Option<String> {
        self.thiet_bi_chon().map(|t| t.ma)
    }

    /// Kết quả kiểm tra của máy đang chọn: (màu, chữ) cho dòng bên phải nút.
    pub(crate) fn ket_qua_kiem_tra_hien(&self) -> Option<(Color32, String)> {
        let kq = self.ket_qua_kiem_tra.as_ref().filter(|k| Some(&k.ma) == self.thiet_bi_chon_ma().as_ref())?;
        Some(match &kq.ket_qua {
            Ok(()) => (d1::XANH_LA, format!("Kết nối tốt · {}", kq.gio)),
            Err(l) => (d1::DO, l.chu()),
        })
    }

    /// Khoá của lượt kiểm: máy đang chọn + nơi lưu (loại, cấu hình, thư mục). `None` khi chưa có máy.
    fn khoa_kiem_tra(&self) -> Option<String> {
        let ma = self.thiet_bi_chon_ma()?;
        Some(format!("{ma}|{}", self.luu_tru.ghi_json()))
    }

    /// Thấy máy mà máy hoặc nơi lưu đã đổi từ lượt kiểm trước: kiểm lại cả hai ở luồng nền.
    fn tu_kiem_tra(&mut self, ctx: &egui::Context) {
        if self.may.is_none() || !matches!(self.ds_may, DsMay::Co(_)) || self.dang_kiem_tra() || self.dang_kiem_tra_luu() {
            return;
        }
        let Some(khoa) = self.khoa_kiem_tra() else { return };
        if self.khoa_tu_kiem.as_ref() == Some(&khoa) {
            return;
        }
        self.kiem_tra_lai(ctx, khoa);
    }

    fn kiem_tra_lai(&mut self, ctx: &egui::Context, khoa: String) {
        self.khoa_tu_kiem = Some(khoa);
        self.kiem_tra_ket_noi(ctx);
        self.kiem_tra_noi_luu(ctx);
    }

    /// Kết quả kiểm máy / nơi lưu cho lượt quét: `None` = đang kiểm hoặc chưa kiểm, `Some(Ok(lời))`, `Some(Err(lý do))`.
    fn tinh_trang_kiem(&self) -> (KetQuaKiemMuc, KetQuaKiemMuc) {
        if self.khoa_kiem_tra() != self.khoa_tu_kiem || self.dang_kiem_tra() || self.dang_kiem_tra_luu() {
            return (None, None);
        }
        let may = self.ket_qua_kiem_tra.as_ref().filter(|k| Some(&k.ma) == self.thiet_bi_chon_ma().as_ref()).map(|k| match &k.ket_qua {
            Ok(()) => Ok("kết nối tốt".to_string()),
            Err(l) => Err(l.chu()),
        });
        let luu = self.ket_qua_kiem_tra_luu.as_ref().filter(|k| k.loai == self.luu_tru.loai).map(|k| k.ket_qua.clone());
        (may, luu)
    }

    /// Máy và nơi lưu hiện tại đều vừa kiểm xong và đạt.
    pub(crate) fn san_sang_quet(&self) -> bool {
        matches!(self.tinh_trang_kiem(), (Some(Ok(_)), Some(Ok(_))))
    }

    /// Bấm Quét ở màn đầu: máy và nơi lưu phải đạt kiểm tra (chưa đạt thì hiện hộp lý do), rồi license → chỗ trống →
    /// lô mới → tiến trình con.
    pub(crate) fn bam_quet(&mut self, ctx: &egui::Context) {
        if !self.man_dau() || self.thiet_bi_chon().is_none() {
            return;
        }
        if !self.san_sang_quet() {
            self.hop_chua_san_sang = true;
            self.tu_kiem_tra(ctx);
            return;
        }
        match self.license.quyet_dinh(ChucNang::ScanCanon) {
            QuyetDinh::Cho => self.chay_sau_license(ctx),
            qd => self.hop_license = Some(HopLicense::moi(qd)),
        }
    }

    fn chay_sau_license(&mut self, ctx: &egui::Context) {
        if let Some(n) = lo::cho_trong(&self.goc) {
            if n < lo::CHO_TRONG_TOI_THIEU {
                self.bao(format!("Ổ đĩa chỉ còn {:.1} GB trống — cần ít nhất {} GB để quét.", n as f64 / (1u64 << 30) as f64, lo::CHO_TRONG_TOI_THIEU >> 30));
                return;
            }
        }
        let Some(mut ho_so) = self.ho_so.get(self.chon).cloned() else { return };
        // Máy không có hai mặt thì quét một mặt, không đổi lựa chọn đã lưu của người dùng
        if self.may_hai_mat() == Some(false) {
            ho_so.mat = Mat::MotMat;
        }
        match Lo::moi_trong(&self.goc, ho_so) {
            Ok(lo) => {
                self.dat_lai_man_quet();
                self.gio_lan.insert(1, gio_cua(std::time::SystemTime::now()));
                self.lo = Some(lo);
                self.khoi_dong_phien(ctx);
                if self.phien.is_none() && self.lo.as_ref().is_some_and(|l| l.trang.is_empty()) {
                    // Không chạy được tiến trình quét: không để lại lô rỗng
                    let loi = self.loi.take();
                    self.bo_lo_dang_mo();
                    if let Some(l) = loi {
                        self.bao(l.chu());
                    }
                }
            }
            Err(e) => self.bao(format!("Không tạo được lô tạm: {e}")),
        }
    }

    fn dat_lai_man_quet(&mut self) {
        self.anh.clear();
        self.luoi = Default::default();
        self.chon_trang = BoChon::default();
        self.tab = Tab::TatCa;
        self.loi = None;
        self.canh_bao = None;
        self.da_bam_dung = false;
        self.hang_doi = 0;
        self.luot = ThongKeLuot::default();
        self.gio_lan.clear();
        self.phong_to = None;
        self.hoan_tac.clear();
    }

    /// Bắt đầu một lần nạp giấy vào lô đang mở (lần đầu hoặc "Quét tiếp").
    pub(crate) fn khoi_dong_phien(&mut self, ctx: &egui::Context) {
        let (Some(may), Some(tb), Some(lo)) = (self.may.clone(), self.thiet_bi_chon(), &self.lo) else { return };
        let (ch, thu_muc, so_dau, lan) = (lo.ho_so.cau_hinh_quet(), lo.thu_muc.clone(), lo.so_ke_tiep(), lo.lan_nap_ke_tiep());
        let ctx2 = ctx.clone();
        let danh_thuc: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx2.request_repaint());
        match PhienQuet::bat_dau(may, &tb, &ch, &thu_muc, so_dau, self.nguong, HanCho::default(), danh_thuc) {
            Ok(p) => {
                self.phien = Some(p);
                self.da_bam_dung = false;
                self.loi = None;
                self.canh_bao = None;
                self.lan_nap = lan;
                self.luot = ThongKeLuot::default();
                self.gio_lan.entry(lan).or_insert_with(|| gio_cua(std::time::SystemTime::now()));
                self.cho_trong = lo::cho_trong(&thu_muc);
            }
            Err(e) => self.loi = Some(e),
        }
    }

    pub(crate) fn bam_dung(&mut self) {
        if let Some(p) = &self.phien {
            p.tien_trinh.dung();
            self.da_bam_dung = true;
        }
    }

    /// Mở lại lô chưa lưu từ đĩa.
    pub(crate) fn mo_lai_lo(&mut self, thu_muc: &std::path::Path, ctx: &egui::Context) {
        match Lo::doc(thu_muc) {
            Ok(lo) => {
                self.dat_lai_man_quet();
                for t in &lo.trang {
                    if let std::collections::hash_map::Entry::Vacant(cho) = self.gio_lan.entry(t.lan_nap) {
                        if let Some(g) = std::fs::metadata(lo.duong_dan_trang(t)).and_then(|m| m.modified()).ok().map(gio_cua) {
                            cho.insert(g);
                        }
                    }
                }
                self.cho_trong = lo::cho_trong(&lo.thu_muc);
                self.lo = Some(lo);
                self.nap_anh_lo_nen(ctx);
            }
            Err(e) => self.bao(format!("Không mở lại được lô: {e}")),
        }
    }

    /// Bỏ lô đang mở: quay về màn đầu, xoá thư mục lô ở luồng nền.
    pub(crate) fn bo_lo_dang_mo(&mut self) {
        if let Some(lo) = self.lo.take() {
            self.xoa_nen(lo.thu_muc);
        }
        self.dat_lai_man_quet();
    }

    pub(crate) fn xoa_nen(&mut self, thu_muc: PathBuf) {
        let (gui, nhan) = channel();
        // Danh sách lô chưa lưu tải lại khi xoá xong
        self.nhan_lo_chua_luu = None;
        self.lo_chua_luu = Some(Vec::new());
        let goc = self.goc.clone();
        std::thread::spawn(move || {
            let _ = Lo::xoa(&thu_muc);
            let _ = gui.send(doc_lo_chua_luu(&goc));
        });
        self.nhan_lo_chua_luu = Some(nhan);
    }

    /// Hỏi trước khi bỏ lô có trang; lô rỗng bỏ luôn.
    pub(crate) fn hoi_bo_lo(&mut self, thu_muc: PathBuf, so_trang: usize, dang_mo: bool) {
        if so_trang == 0 && dang_mo {
            self.bo_lo_dang_mo();
        } else {
            self.hoi_bo = Some(HoiBo { thu_muc, so_trang, dang_mo });
        }
    }

    /// Số PDF sẽ ra nếu lưu ngay (theo hồ sơ của lô).
    pub(crate) fn so_pdf_se_ra(&self) -> usize {
        self.lo.as_ref().map_or(0, |lo| xuat::chia(lo, &lo.ho_so).len())
    }

    /// Đổi cách chia file của lô đang mở.
    pub(crate) fn dat_chia(&mut self, chia: ChiaFile) {
        if let Some(lo) = &mut self.lo {
            if lo.ho_so.chia != chia {
                lo.ho_so.chia = chia;
                lo.danh_dau_da_doi();
                let _ = lo.ghi_neu_can(Instant::now(), true);
            }
        }
    }

    // ---- Lưu PDF ----

    /// Bấm Lưu: còn trang nghi trắng chưa duyệt thì hỏi trước, không tự bỏ trang nào.
    pub(crate) fn mo_luu(&mut self) {
        let Some(lo) = &self.lo else { return };
        if self.phien.is_some() || self.xuat.is_some() || self.hop_luu.is_some() || self.hoi_nghi {
            return;
        }
        if lo.chua_xac_nhan() > 0 {
            self.hoi_nghi = true;
        } else {
            self.hop_luu = Some(hop_luu::HopLuu::tu_ho_so(&lo.ho_so, &self.luu_tru.thu_muc));
        }
    }

    /// Xác nhận ở hộp Lưu: nhớ lựa chọn vào lô và hồ sơ, kiểm lượt license rồi xuất ở luồng nền.
    fn xac_nhan_luu(&mut self, ctx: &egui::Context) {
        let Some(h) = self.hop_luu.take() else { return };
        // Đích đám mây chưa đủ cấu hình / khoá: báo trước khi ghi PDF, để khỏi ghi xong mới biết không tải lên được
        if self.luu_tru.loai.la_may_chu() {
            if let Err(e) = self.khach_s3(false) {
                self.hop_loi = Some(format!("Chưa tải lên được {}: {} Chọn lại nơi lưu ở ô Lưu vào, hoặc chọn Ổ cứng.", self.ten_noi_luu(), e.chu()));
                self.hop_luu = Some(h);
                return;
            }
        }
        let Some(lo) = &mut self.lo else { return };
        let dich = h.thu_muc.trim().to_string();
        if let Err(e) = std::fs::create_dir_all(&dich) {
            self.hop_loi = Some(format!("Không tạo được thư mục {dich}: {e}"));
            self.hop_luu = Some(h);
            return;
        }
        lo.ho_so.thu_muc_dich.clone_from(&dich);
        if self.luu_tru.thu_muc != dich {
            self.luu_tru.thu_muc = dich;
            self.ghi_luu_tru = true;
        }
        lo.ho_so.tien_to = h.tien_to.trim().to_string();
        lo.ho_so.chia = h.chia;
        lo.ho_so.mo_boc_tach = h.mo_boc_tach;
        lo.danh_dau_da_doi();
        self.ghi_ho_so = true;
        self.bat_dau_xuat(ctx);
    }

    /// Hết lượt thì hiện hộp license ngay, không đợi tới lúc ghi.
    fn bat_dau_xuat(&mut self, ctx: &egui::Context) {
        match self.license.quyet_dinh(ChucNang::ScanCanon) {
            QuyetDinh::Cho => self.chay_xuat(ctx),
            qd => {
                self.cho_luu = true;
                self.hop_license = Some(HopLicense::moi(qd));
            }
        }
    }

    /// Mỗi PDF xin một lượt (`bat_dau`) trước khi ghi và báo xong sau khi ghi; việc chờ trạm nằm ở luồng xuất.
    fn chay_xuat(&mut self, ctx: &egui::Context) {
        let Some(lo) = &self.lo else { return };
        let ho_so = lo.ho_so.clone();
        let (kt1, kt2, ctx2) = (self.license.clone(), self.license.clone(), ctx.clone());
        let cap: xuat::CapLuot = Arc::new(move || kt1.bat_dau(ChucNang::ScanCanon));
        let xong: xuat::XongLuot = Arc::new(move |lan, ok| kt2.ket_thuc(lan, ok));
        let nen = xuat::xuat_nen(lo, &ho_so, cap, xong, Arc::new(move || ctx2.request_repaint()));
        self.xuat = Some(DangXuat { nen, tien_do: TienDoXuat { xong: 0, tong: 0 }, thu_muc: ho_so.thu_muc_dich });
    }

    fn nhan_xuat(&mut self, ctx: &egui::Context) {
        let Some(x) = &mut self.xuat else { return };
        let mut ket = None;
        for sk in x.nen.nhan.try_iter() {
            match sk {
                SuKienXuat::TienDo(t) => x.tien_do = t,
                SuKienXuat::Xong(kq) => ket = Some(kq),
            }
        }
        if ket.is_none() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(kq) = ket {
            self.ket_thuc_xuat(kq, ctx);
        }
    }

    fn ket_thuc_xuat(&mut self, kq: KetQuaXuat, ctx: &egui::Context) {
        let Some(dang) = self.xuat.take() else { return };
        // PDF đã ghi ở máy (dù chỉ một phần) thì tải lên đám mây; bản trên máy luôn được giữ
        let len_may_chu = self.luu_tru.loai.la_may_chu() && !kq.da_ghi.is_empty();
        if len_may_chu {
            self.bat_dau_tai_len(kq.da_ghi.clone(), 0, ctx);
        }
        if !kq.da_ghi.is_empty() {
            self.gan_nhat = Some(MucGanDay::moi(crate::giao_dien::gan_day::ChucNang::ScanCanon, dang.thu_muc.clone(), kq.tinh_trang()));
        }
        let mo_bt = self.lo.as_ref().is_some_and(|l| l.ho_so.mo_boc_tach);
        let xoa = match &mut self.lo {
            Some(lo) => xuat::ap_ket_qua_vao_lo(lo, &kq),
            None => Ok(false),
        };
        let con_lai = self.lo.as_ref().map_or(0, |l| l.trang.len());
        match xoa {
            Err(e) => {
                self.hop_loi = Some(format!("Đã ghi {} PDF nhưng không cập nhật được lô tạm: {e}", kq.da_ghi.len()));
                return;
            }
            Ok(true) => {
                // Lô đã lưu hết và đã xoá: về màn đầu, danh sách lô chưa lưu đọc lại
                self.lo = None;
                self.dat_lai_man_quet();
                self.lo_chua_luu = None;
                self.nhan_lo_chua_luu = None;
                self.bao(format!("Đã lưu {} PDF ({} trang) vào {}", kq.da_ghi.len(), kq.so_trang, dang.thu_muc));
                if mo_bt && !kq.da_ghi.is_empty() {
                    let ban_sao = (PathBuf::from(&dang.thu_muc), kq.da_ghi.clone());
                    if len_may_chu {
                        self.cho_boc_tach = Some(ban_sao);
                    } else {
                        self.mo_boc_tach = Some(ban_sao);
                    }
                }
                return;
            }
            Ok(false) => {}
        }
        // Dừng giữa chừng: các PDF đã ghi giữ nguyên, lô tạm còn phần chưa lưu
        let da = if kq.da_ghi.is_empty() { String::new() } else { format!("Đã lưu {} PDF; ", kq.da_ghi.len()) };
        if let Some(qd) = kq.dung_vi {
            self.cho_luu = true;
            self.hop_license = Some(HopLicense::moi(qd));
            self.bao(format!("{da}còn {con_lai} trang chưa lưu."));
        } else if kq.loi.as_deref() == Some(DA_DUNG) {
            self.bao(format!("{da}đã dừng lưu, còn {con_lai} trang trong lô."));
        } else if let Some(e) = kq.loi {
            self.hop_loi = Some(format!("{da}không lưu tiếp được: {e}. Còn {con_lai} trang trong lô."));
        }
    }

    fn ve_hop_luu(&mut self, ctx: &egui::Context) {
        use crate::giao_dien::khung_hop as kh;
        if self.hoi_nghi {
            let (chua, chac) = self.lo.as_ref().map_or((0, 0), |l| (l.chua_xac_nhan(), l.chac_trang_chua_xac_nhan()));
            match hop_luu::hop_hoi_nghi(ctx, chac, chua.saturating_sub(chac)) {
                hop_luu::LuaChonNghi::Mo => {}
                hop_luu::LuaChonNghi::Huy => self.hoi_nghi = false,
                hop_luu::LuaChonNghi::Xem => {
                    self.hoi_nghi = false;
                    self.tab = Tab::NghiTrang;
                }
                hop_luu::LuaChonNghi::GiuHet => {
                    self.hoi_nghi = false;
                    self.lam_duyet(duyet::ViecDuyet::GiuHet);
                    self.mo_luu();
                }
                hop_luu::LuaChonNghi::BoHet => {
                    self.hoi_nghi = false;
                    self.lam_duyet(duyet::ViecDuyet::BoHet);
                    self.mo_luu();
                }
            }
        }
        let dich_may = self.luu_tru.loai.la_may_chu().then(|| format!("{} · {}", self.ten_noi_luu(), self.duong_dan_noi_luu().unwrap_or_else(|| "chưa chọn thư mục".into())));
        let ma_chon = self.kho_dang_chon().map(|k| k.ma.clone());
        let (ds_kho, dang_chon_kho) = (self.kho_ds.clone(), self.hop_kho.is_some());
        let bm_luu = Arc::clone(&self.kho_bi_mat);
        if let Some(h) = &mut self.hop_luu {
            let (tt, luot) = (self.lo.as_ref().map(hop_luu::tom_tat).unwrap_or_default(), self.license.luot());
            let noi = hop_luu::NoiLuuHien { dich_may: dich_may.as_deref(), ds_kho: &ds_kho, ma_dang_chon: ma_chon.as_deref(), bm: &*bm_luu };
            // Đang chọn kho / đăng nhập kho: hộp Lưu tạm ẩn, xong thì hiện lại
            let ket = if dang_chon_kho { hop_luu::KetQuaLuu::Mo } else { h.ve(ctx, &tt, luot, &noi) };
            match ket {
                hop_luu::KetQuaLuu::Mo => {}
                hop_luu::KetQuaLuu::Huy => self.hop_luu = None,
                hop_luu::KetQuaLuu::Luu => self.xac_nhan_luu(ctx),
                hop_luu::KetQuaLuu::DoiNoiLuu(l) => self.viec_noi_luu = Some(l),
            }
        }
        if let Some(x) = &self.xuat {
            let (xong, tong) = (x.tien_do.xong, x.tien_do.tong);
            let mut huy = false;
            if !crate::giao_dien::chu_de::la_co_dien(ctx) {
                huy = hop_luu::hop_dang_luu_red_hat(ctx, xong, tong);
            } else {
                kh::hop(ctx, "sc_dang_luu", 380.0, "Đang lưu PDF", |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label(egui::RichText::new(format!("Đã ghi {xong} / {tong} PDF")).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU));
                        ui.add(egui::ProgressBar::new(if tong == 0 { 0.0 } else { xong as f32 / tong as f32 }).desired_height(8.0));
                    });
                    kh::chan(ui, |ui| {
                        if ui.add(kh::nut_chan("Dừng lưu")).clicked() {
                            huy = true;
                        }
                    });
                });
            }
            if huy {
                x.nen.huy();
            }
        }
        if let Some(e) = self.hop_loi.clone().filter(|_| !crate::giao_dien::chu_de::la_co_dien(ctx)) {
            if hop_luu::hop_loi_red_hat(ctx, "sc_hop_loi", "Không lưu được", &e) {
                self.hop_loi = None;
            }
        } else if let Some(e) = self.hop_loi.clone() {
            let mut dong = false;
            let ph = kh::hop(ctx, "sc_hop_loi", 440.0, "Không lưu được", |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(egui::RichText::new(&e).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)).wrap());
                });
                kh::chan(ui, |ui| {
                    if ui.add(kh::nut_chan("Đóng")).clicked() {
                        dong = true;
                    }
                });
            });
            if dong || ph.should_close() {
                self.hop_loi = None;
            }
        }
    }

    // ---- Hộp thoại ----

    fn ve_hop(&mut self, ctx: &egui::Context) {
        if let Some(h) = &mut self.hop_license {
            match h.ve(ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => {
                    self.hop_license = None;
                    self.cho_luu = false;
                }
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    if std::mem::take(&mut self.cho_luu) {
                        self.chay_xuat(ctx);
                    } else {
                        self.chay_sau_license(ctx);
                    }
                }
            }
        }
        self.ve_hop_chua_san_sang(ctx);
        if let Some(h) = self.hoi_bo.clone() {
            use crate::giao_dien::khung_hop as kh;
            let mut quyet = None;
            if !crate::giao_dien::chu_de::la_co_dien(ctx) {
                quyet = hop_luu::hop_bo_lo_red_hat(ctx, h.so_trang);
            } else {
                let ph = kh::hop(ctx, "sc_hoi_bo", 420.0, "Bỏ lô này?", |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(egui::RichText::new(format!("Lô có {} trang chưa lưu sẽ bị xoá khỏi máy. Không thể khôi phục.", h.so_trang)).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)).wrap());
                    });
                    kh::chan(ui, |ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Bỏ lô").size(crate::giao_dien::chu_de::co(12.0)).color(Color32::WHITE)).fill(Color32::from_rgb(0xb9, 0x1c, 0x1c)).min_size(egui::vec2(crate::giao_dien::chu_de::khung(64.0), crate::giao_dien::chu_de::khung(24.0)))).clicked() {
                            quyet = Some(true);
                        }
                        if ui.add(kh::nut_chan("Huỷ")).clicked() {
                            quyet = Some(false);
                        }
                    });
                });
                if ph.should_close() && quyet.is_none() {
                    quyet = Some(false);
                }
            }
            match quyet {
                Some(true) => {
                    self.hoi_bo = None;
                    if h.dang_mo {
                        self.bo_lo_dang_mo();
                    } else {
                        self.xoa_nen(h.thu_muc);
                    }
                }
                Some(false) => self.hoi_bo = None,
                None => {}
            }
        }
        if let Some(p) = &mut self.phong_to {
            let tt = self.lo.as_ref().map(|lo| (lo.thu_muc.clone(), lo.trang.iter().filter_map(|t| so_tu_ten_tep(&t.tep)).collect::<Vec<u32>>()));
            if let Some(tt) = tt {
                if p.ve(ctx, &tt.0, &tt.1) {
                    self.phong_to = None;
                }
            } else {
                self.phong_to = None;
            }
        }
    }

    /// Hộp "Chưa sẵn sàng quét": từng mục kiểm (máy, nơi lưu) với kết quả; Kiểm tra lại / Quét ngay / Đóng.
    fn ve_hop_chua_san_sang(&mut self, ctx: &egui::Context) {
        use crate::giao_dien::khung_hop as kh;
        if !self.hop_chua_san_sang {
            return;
        }
        let (may, luu) = self.tinh_trang_kiem();
        let xong = matches!((&may, &luu), (Some(Ok(_)), Some(Ok(_))));
        let dang = self.dang_kiem_tra() || self.dang_kiem_tra_luu() || self.khoa_kiem_tra() != self.khoa_tu_kiem;
        let o_cung = self.luu_tru.loai == LoaiLuuTru::OCung;
        let luu_loi = matches!(luu, Some(Err(_)));
        let (mut kiem_lai, mut quet, mut sua, mut dong) = (false, false, false, false);
        let ph = kh::hop(ctx, "sc_hop_chua_san_sang", 460.0, if xong { "Sẵn sàng quét" } else { "Chưa sẵn sàng quét" }, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                for (ten, kq) in [("Máy scan", &may), ("Nơi lưu", &luu)] {
                    let (mau, chu, icon) = match kq {
                        Some(Ok(m)) => (d1::XANH_LA, m.clone(), Some("tt_xong")),
                        Some(Err(e)) => (d1::DO, e.clone(), Some("tt_mat")),
                        None => (MD_CHU_PHU, "đang kiểm…".to_string(), None),
                    };
                    ui.horizontal_top(|ui| {
                        let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, crate::giao_dien::chu_de::khung(18.0)), egui::Sense::hover());
                        if let Some(icon) = icon {
                            crate::giao_dien::icon_svg::ve(ui, egui::Rect::from_center_size(o.center(), egui::vec2(15.0, 15.0)), icon, Some(mau));
                        }
                        ui.add_sized([crate::giao_dien::chu_de::co(62.0), crate::giao_dien::chu_de::khung(18.0)], egui::Label::new(egui::RichText::new(ten).size(crate::giao_dien::chu_de::co(13.0)).strong().color(MD_CHU)));
                        ui.add(egui::Label::new(egui::RichText::new(chu).size(crate::giao_dien::chu_de::co(13.0)).color(mau)).wrap());
                    });
                }
                if !xong && !dang {
                    ui.add(egui::Label::new(egui::RichText::new("Sửa xong bấm Kiểm tra lại. Chỉ quét được khi cả hai đều đạt.").size(crate::giao_dien::chu_de::co(12.0)).color(MD_CHU_PHU)).wrap());
                }
            });
            kh::chan(ui, |ui| {
                if xong && ui.add(egui::Button::new(egui::RichText::new("Quét ngay").size(crate::giao_dien::chu_de::co(12.0)).color(Color32::WHITE)).fill(XANH_NUT).min_size(egui::vec2(crate::giao_dien::chu_de::khung(72.0), crate::giao_dien::chu_de::khung(24.0)))).clicked() {
                    quet = true;
                }
                if ui.add_enabled(!dang, kh::nut_chan("Kiểm tra lại")).clicked() {
                    kiem_lai = true;
                }
                if luu_loi && ui.add(kh::nut_chan(if o_cung { "Chọn thư mục…" } else { "Cấu hình…" })).clicked() {
                    sua = true;
                }
                if ui.add(kh::nut_chan("Đóng")).clicked() {
                    dong = true;
                }
            });
        });
        if kiem_lai {
            if let Some(khoa) = self.khoa_kiem_tra() {
                self.kiem_tra_lai(ctx, khoa);
            }
        }
        if sua {
            if o_cung {
                self.chon_thu_muc_luu(ctx);
            } else {
                self.mo_cau_hinh = true;
                dong = true;
            }
        }
        if quet {
            self.hop_chua_san_sang = false;
            self.bam_quet(ctx);
        } else if dong || ph.should_close() {
            self.hop_chua_san_sang = false;
        }
    }

    fn ve_thong_bao(&mut self, ctx: &egui::Context) {
        let Some((chu, luc)) = &self.thong_bao else { return };
        if luc.elapsed() > Duration::from_secs(5) {
            self.thong_bao = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::Area::new(egui::Id::NULL.with("sc_thong_bao")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::from_rgb(0x1f, 0x29, 0x37)).corner_radius(4).inner_margin(egui::Margin::symmetric(14, 7)).show(ui, |ui| {
                ui.label(egui::RichText::new(chu.as_str()).size(crate::giao_dien::chu_de::co(12.0)).color(Color32::WHITE));
            });
        });
    }

    // ---- Màn đầu ----

    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tu_kiem_tra(&ctx);
        // F5 = Quét (khi không gõ vào ô chữ nào)
        if self.may.is_some() && self.hop_license.is_none() && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.bam_quet(&ctx);
        }
        let bam = man_dau::ve_voi(ui, &man_dau::SCAN_CANON, Some(&mut d1::D1 { co_dien: crate::giao_dien::chu_de::la_co_dien(ui.ctx()), man: self }), None);
        if let Some(BamManDau::Lenh(NUT_QUET)) = bam {
            self.bam_quet(&ctx);
        }
    }

    pub(crate) fn ten_may(&self) -> Option<&str> {
        match &self.ds_may {
            DsMay::Co(ds) => self.thiet_bi_chon().and_then(|t| ds.iter().find(|x| x.ma == t.ma)).map(|t| t.ten.as_str()),
            _ => None,
        }
    }
}

/// Thư mục lưu có tồn tại và ghi được không (ghi rồi xoá một file thử nhỏ).
pub(crate) fn kiem_tra_thu_muc(thu_muc: &str) -> Result<String, String> {
    let t = thu_muc.trim();
    if t.is_empty() {
        return Err("Chưa chọn thư mục lưu PDF.".into());
    }
    let p = std::path::Path::new(t);
    if !p.is_dir() {
        return Err("Thư mục không tồn tại.".into());
    }
    let thu = p.join(format!(".sohoa-sm-kiem-tra-{}.tmp", std::process::id()));
    std::fs::write(&thu, b"sohoa-sm").map_err(|e| format!("Không ghi được vào thư mục: {e}"))?;
    let _ = std::fs::remove_file(&thu);
    Ok("thư mục có thật và ghi được".into())
}

pub(crate) fn la_loi_ket_noi(l: &LoiQuet) -> bool {
    matches!(l, LoiQuet::MatKetNoi | LoiQuet::Treo | LoiQuet::KhongThayMay | LoiQuet::KhongCoDsm)
}

/// Đặt trạng thái cho chụp màn hình và kiểm thử ngoài module.
#[cfg(test)]
impl ManScanCanon {
    pub(crate) fn chi_tiet_may_cho_thu(&self) -> String {
        d1::chi_tiet_may(self)
    }

    pub(crate) fn thu_dat_loi(&mut self, l: LoiQuet) {
        self.loi = Some(l);
    }

    pub(crate) fn thu_chon_tab_nghi(&mut self) {
        self.tab = Tab::NghiTrang;
    }

    pub(crate) fn thu_dat_scanimage(&mut self, duong_dan: &str) {
        self.duong_scanimage = Some(PathBuf::from(duong_dan));
    }

    pub(crate) fn thu_so_trang(&self) -> usize {
        self.lo.as_ref().map_or(0, |l| l.trang.len())
    }

    pub(crate) fn thu_phien_dang_chay(&self) -> bool {
        self.phien.is_some()
    }

    pub(crate) fn thu_san_sang_may(&self) -> bool {
        matches!(self.ds_may, DsMay::Co(_) | DsMay::Loi(_))
    }

    pub(crate) fn thu_san_sang(&self) -> bool {
        (matches!(self.ds_may, DsMay::Loi(_)) || (matches!(self.ds_may, DsMay::Co(_)) && self.san_sang_quet())) && self.lo_chua_luu.is_some()
    }

    pub(crate) fn thu_chon_trang(&mut self, so: &[u32]) {
        self.chon_trang.bo_het();
        for (i, s) in so.iter().enumerate() {
            let phu = crate::giao_dien::bo_chon::PhimPhu { ctrl: i > 0, shift: false };
            self.chon_trang.nhan(Some(*s), phu, so);
        }
    }

    pub(crate) fn thu_bo_het_va_mo_luu(&mut self) {
        self.hoi_nghi = false;
        self.lam_duyet(duyet::ViecDuyet::BoHet);
        self.mo_luu();
    }
}
