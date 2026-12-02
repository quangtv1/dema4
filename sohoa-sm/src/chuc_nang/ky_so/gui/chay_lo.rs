//! Chạy lô ký từ giao diện: dựng yêu cầu, hỏi trùng tên và lượt license, mở khoá token ở luồng nền (hỏi PIN qua
//! kênh), chạy lô, nhận sự kiện, và các hộp tiến độ / kết quả / hỏi dấu thời gian.
//!
//! Luồng nền mở khoá chặn ở bước hỏi PIN cho tới khi hộp PIN trả lời; PIN đi thẳng từ hộp PIN sang lõi, không qua
//! trạng thái nào khác. Mở khoá và ký thử xong mới đặt lượt license, nên PIN sai hay token hỏng không tốn lượt.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Sense, Stroke};
use zeroize::Zeroizing;

use super::chon_chung_thu::ngay_tu_unix;
use super::hop_pin::{self, HopPin, KetQuaPin};
use super::kieu::{self, font, KieuNut};
use super::{ManKySo, TrangThaiFile};
use crate::chung::license::{ChucNang, KiemTra, QuyetDinh};
use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
use crate::chuc_nang::ky_so::core::lo::chay::{chay_nen, LoNen};
use crate::chuc_nang::ky_so::core::lo::duong_ra::{ke_hoach, RaDuKien, XuLyTrung};
use crate::chuc_nang::ky_so::core::lo::mo_khoa::{mo_khoa, KhoaDaMo, YeuCauMoKhoa};
use crate::chuc_nang::ky_so::core::lo::{DieuKhien, LyDoTamDung, SuKien, TongKet, YeuCauLo};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::chuoi::intermediates_for;
use crate::chuc_nang::ky_so::core::mat_ma::tsa::TsaClient;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, CertEntry, NguonKhoa, SigningKey};
use crate::chuc_nang::ky_so::core::pin::KhoPin;
use crate::giao_dien::hop_license::{HopLicense, KetQuaHop};
use crate::giao_dien::khung_hop as kh;

/// Tin từ luồng nền mở khoá / khởi động lô gửi về giao diện.
enum Tin {
    HoiPin(Sender<Option<Zeroizing<String>>>),
    DaMo { khoa: Arc<dyn SigningKey>, canh_bao: Option<String> },
    Loi(LoiKy),
    Lo(LoNen),
    HetLuot(QuyetDinh),
}

/// Thông tin chứng thư để hiện ở hộp PIN (không có gì bí mật).
#[derive(Clone)]
pub(super) struct TomTatChungThu {
    pub ten: String,
    pub dong_phu: String,
}

impl TomTatChungThu {
    fn tu(c: &CertEntry) -> Self {
        let mut phan: Vec<String> = Vec::new();
        if let Some(p) = &c.key_provider {
            phan.push(p.clone());
        }
        phan.push(c.issuer_common_name.clone());
        phan.push(format!("hạn {}", ngay_tu_unix(c.valid_to)));
        Self { ten: c.common_name.clone(), dong_phu: phan.join(" · ") }
    }
}

/// Luồng nền đang mở khoá / khởi động lô.
struct DangMo {
    nhan: Receiver<Tin>,
    /// Mở khoá để tiếp tục lô đang tạm dừng (không khởi động lô mới).
    tiep: bool,
    thumbprint: String,
    nho_pin: bool,
    yc: Option<YeuCauLo>,
    da_huy: bool,
    tom_tat: TomTatChungThu,
}

/// Luồng nền đang kết nối token theo yêu cầu từ popup "Sửa dấu và kết nối".
struct DangKetNoi {
    nhan: Receiver<Result<KhoaDaMo, LoiKy>>,
    thumbprint: String,
}

/// Lô đang chạy hoặc vừa xong (hộp tiến độ / kết quả còn mở).
pub(super) struct DangChay {
    nhan: Receiver<SuKien>,
    dk: Arc<DieuKhien>,
    yc: YeuCauLo,
    tong: usize,
    ok: usize,
    loi: usize,
    vua_xong: String,
    co_tsa: Option<bool>,
    tam_dung: Option<LyDoTamDung>,
    ket_thuc: Option<TongKet>,
    /// (tên, lý do, chưa ký) của file lỗi / chưa ký.
    bang: Vec<(String, String, bool)>,
    /// Đóng hộp ngay khi lô kết thúc (người dùng bấm Đóng lúc đang tạm dừng).
    dong_sau: bool,
    /// Vị trí trong `yc.files` của các file lỗi ở lượt này (để "Ký lại file lỗi").
    loi_i: Vec<usize>,
    /// Lần ký này đã ký được bao nhiêu file ở các lượt trước (lượt ký lại cộng dồn tiếp vào đây).
    ok_truoc: usize,
    /// Tổng số file của cả lần ký (lượt ký lại chỉ chạy các file lỗi nhưng các con số vẫn tính trên tổng này).
    tong_goc: usize,
    /// Lượt thứ mấy của lần ký: 1 = lượt đầu, từ 2 là ký lại file lỗi.
    luot: u32,
    bat_dau: Instant,
}

/// Trạng thái chạy lô của màn.
#[derive(Default)]
pub(crate) struct ChayLo {
    pub xem: Option<usize>,
    /// Chỉ số `ds` của từng file trong lô (theo thứ tự `YeuCauLo::files`).
    pub(super) map: Vec<usize>,
    yc_cho: Option<YeuCauLo>,
    trung: Option<Vec<RaDuKien>>,
    mo: Option<DangMo>,
    pin: Option<HopPin>,
    lo: Option<DangChay>,
    /// Lượt ký lại đang được khởi động: (đã ký ở các lượt trước, tổng của lần ký, số thứ tự lượt).
    ky_lai: Option<(usize, usize, u32)>,
    /// (file nguồn, file kết quả) của các file vừa ký xong, chờ đưa vào danh sách.
    pub(super) ra_moi: Vec<(PathBuf, PathBuf)>,
    /// File đang xem lúc bấm Ký số: ký xong thì chuyển sang xem bản đã ký của chính file này.
    pub(super) xem_luc_ky: Option<PathBuf>,
    khoa: Option<Arc<dyn SigningKey>>,
    /// Thumbprint chứng thư của `khoa` (đổi chứng thư thì coi như chưa kết nối).
    tp_khoa: Option<String>,
    ket_noi: Option<DangKetNoi>,
    /// Lý do lần kết nối gần nhất không được (hiện trong popup).
    pub(super) loi_ket_noi: Option<String>,
    /// Lô đang chờ: bấm Ký số khi chưa kết nối, kết nối xong thì ký luôn.
    pub(super) ky_sau_ket_noi: Option<YeuCauLo>,
    hop_license: Option<HopLicense>,
    loi: Option<String>,
    /// Lý do PIN trước đó không đúng, hiện ở hộp PIN lần sau.
    pin_sai: Option<String>,
    thu_muc_ra: Option<PathBuf>,
    /// Đã qua trùng tên và kiểm lượt: khung hình sau mở khoá và chạy.
    mo_khoa_cho: bool,
    /// Test: bỏ yêu cầu chuỗi chứng thư về CA thật và thêm CA thử vào chuỗi (khoá thử không có CA ghim).
    #[cfg(test)]
    pub(crate) thu_khong_tin_cay: bool,
    #[cfg(test)]
    pub(crate) chuoi_thu: Vec<Cert>,
}

impl ChayLo {
    pub(super) fn dang_chay(&self) -> bool {
        self.mo.is_some() || self.lo.as_ref().is_some_and(|l| l.ket_thuc.is_none())
    }

    pub(super) fn co_hop(&self) -> bool {
        self.mo.is_some() || self.pin.is_some() || self.lo.is_some() || self.trung.is_some() || self.hop_license.is_some() || self.loi.is_some() || self.mo_khoa_cho
    }

    pub(super) fn can_ve_lai(&self) -> bool {
        self.dang_chay() || self.ket_noi.is_some()
    }

    pub(super) fn thu_muc_ra(&self) -> Option<PathBuf> {
        self.thu_muc_ra.clone()
    }

    /// Bỏ mọi trạng thái chạy (mở thư mục khác). Chỉ gọi khi không chạy.
    pub(super) fn dat_lai(&mut self) {
        #[cfg(test)]
        let (thu_khong_tin_cay, chuoi_thu) = (self.thu_khong_tin_cay, std::mem::take(&mut self.chuoi_thu));
        *self = Self::default();
        #[cfg(test)]
        {
            self.thu_khong_tin_cay = thu_khong_tin_cay;
            self.chuoi_thu = chuoi_thu;
        }
    }

    #[cfg(test)]
    pub(crate) fn hop_pin_dang_mo(&self) -> bool {
        self.pin.is_some()
    }

    #[cfg(test)]
    pub(crate) fn da_ky_duoc(&self) -> usize {
        self.lo.as_ref().map_or(0, |l| l.ok)
    }

    #[cfg(test)]
    pub(crate) fn dang_tam_dung_rut_token(&self) -> bool {
        self.lo.as_ref().is_some_and(|l| l.tam_dung == Some(LyDoTamDung::RutToken) && l.ket_thuc.is_none())
    }

    #[cfg(test)]
    pub(crate) fn hoi_khong_tsa(&self) -> bool {
        self.lo.as_ref().and_then(|l| l.ket_thuc.as_ref()).is_some_and(|t| t.can_hoi_khong_tsa)
    }

    #[cfg(test)]
    pub(crate) fn chi_tiet(&self) -> String {
        self.lo.as_ref().map(|l| format!("{:?} {:?}", l.bang, l.ket_thuc)).unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn da_ket_thuc(&self) -> bool {
        self.lo.as_ref().is_some_and(|l| l.ket_thuc.is_some())
    }
}

/// Những gì luồng nền cần để mở khoá và chạy lô.
#[derive(Clone)]
struct Nen {
    nguon: Arc<dyn NguonKhoa>,
    kho_pin: Arc<dyn KhoPin>,
    license: Arc<KiemTra>,
    thumbprint: String,
    nho_pin: bool,
    /// Chứng thư trung gian thêm vào chuỗi (chỉ test có; bản chạy thật không thêm gì).
    chuoi_them: Vec<Cert>,
}

fn gui_thread_mo(tx: Sender<Tin>, nen: Nen, yc: Option<YeuCauLo>) {
    std::thread::spawn(move || {
        let hoi = || {
            let (tl_tx, tl_rx) = mpsc::channel();
            tx.send(Tin::HoiPin(tl_tx)).ok()?;
            tl_rx.recv().ok().flatten()
        };
        let mo = mo_khoa(&YeuCauMoKhoa { nguon: nen.nguon.as_ref(), kho_pin: nen.kho_pin.as_ref(), thumbprint: &nen.thumbprint, nho_pin: nen.nho_pin, hoi_pin: &hoi });
        let da_mo = match mo {
            Ok(k) => k,
            Err(e) => {
                let _ = tx.send(Tin::Loi(e));
                return;
            }
        };
        let _ = tx.send(Tin::DaMo { khoa: da_mo.khoa.clone(), canh_bao: da_mo.canh_bao });
        if let Some(yc) = yc {
            dua_vao_lo(&tx, yc, da_mo.khoa, &nen, false);
        }
    });
}

/// Đặt lượt license rồi chạy lô; gửi `Lo` hoặc `HetLuot` về giao diện.
fn dua_vao_lo(tx: &Sender<Tin>, yc: YeuCauLo, khoa: Arc<dyn SigningKey>, nen: &Nen, mien_luot: bool) {
    // Ký lại file lỗi của một lần ký đã tính lượt: không đặt thêm lượt
    let lan = if mien_luot { Ok(None) } else { nen.license.bat_dau(ChucNang::KySo).map(Some) };
    match lan {
        Ok(lan) => {
            let mut chuoi = intermediates_for(khoa.certificate());
            chuoi.extend(nen.chuoi_them.iter().cloned());
            let tsa = (!yc.cau_hinh.tsa.trim().is_empty()).then(|| TsaClient::new(&yc.cau_hinh.tsa));
            let (n, tp) = (nen.nguon.clone(), nen.thumbprint.clone());
            let con_cam: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(move || n.con_cam(&tp));
            let _ = tx.send(Tin::Lo(chay_nen(yc, khoa, chuoi, tsa, Some(con_cam), nen.license.clone(), lan)));
        }
        Err(qd) => {
            let _ = tx.send(Tin::HetLuot(qd));
        }
    }
}

impl ManKySo {
    /// Bấm "Ký số (n)": dựng yêu cầu, hỏi trùng tên, kiểm lượt, rồi mở khoá và chạy.
    pub(super) fn bam_ky(&mut self, cfg: &CauHinhKySo) {
        if self.dang_chay() || self.co_hop() || self.chung_thu.chung_thu_chon().is_none() {
            return;
        }
        let (map, files): (Vec<usize>, Vec<PathBuf>) = self.ds.iter().enumerate().filter(|(_, m)| self.se_ky(m)).map(|(i, m)| (i, m.f.duong_dan.clone())).unzip();
        self.chay.xem_luc_ky = self.chay.xem.and_then(|i| self.ds.get(i)).map(|m| m.f.duong_dan.clone());
        self.chay.ra_moi.clear();
        #[allow(unused_mut)]
        let mut yc = YeuCauLo::moi(files, cfg.clone(), self.tuy_chon_ra(cfg.ra, XuLyTrung::GiuCaHai));
        yc.neo = self.vt.neo_cho(&yc.files);
        #[cfg(test)]
        {
            yc.yeu_cau_tin_cay = !self.chay.thu_khong_tin_cay;
        }
        if let Err(e) = yc.kiem_tra() {
            self.chay.loi = Some(e.message);
            return;
        }
        self.chay.map = map;
        let ke = ke_hoach(&yc.files, &yc.ra);
        if ke.iter().any(|k| k.da_co) {
            self.chay.trung = Some(ke);
            self.chay.yc_cho = Some(yc);
            return;
        }
        self.sau_trung_ten(yc);
    }

    /// Kiểm lượt license (không đặt chỗ) rồi mở khoá.
    fn sau_trung_ten(&mut self, yc: YeuCauLo) {
        match self.license.quyet_dinh(ChucNang::KySo) {
            QuyetDinh::Cho => self.chay.yc_cho = Some(yc),
            qd => {
                self.chay.hop_license = Some(HopLicense::moi(qd));
                self.chay.yc_cho = Some(yc);
                return;
            }
        }
        // Mở khoá cần `nguon` và `cfg`: bước này được `cac_hop` làm ở khung hình ngay sau (có đủ hai thứ).
        self.chay.mo_khoa_cho = true;
    }

    fn khoi_dong_mo(&mut self, yc: Option<YeuCauLo>, tiep: bool, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let Some(ct) = self.chung_thu.chung_thu_chon().cloned() else {
            self.chay.loi = Some("Chưa chọn chứng thư ký được.".to_owned());
            return;
        };
        let (tx, rx) = mpsc::channel();
        gui_thread_mo(tx, self.nen(nguon, &ct.thumbprint, cfg.nho_pin), yc.clone());
        self.chay.mo = Some(DangMo { nhan: rx, tiep, thumbprint: ct.thumbprint.clone(), nho_pin: cfg.nho_pin, yc, da_huy: false, tom_tat: TomTatChungThu::tu(&ct) });
    }

    fn nen(&self, nguon: &Arc<dyn NguonKhoa>, thumbprint: &str, nho_pin: bool) -> Nen {
        #[cfg(test)]
        let chuoi_them = self.chay.chuoi_thu.clone();
        #[cfg(not(test))]
        let chuoi_them = Vec::new();
        Nen { nguon: nguon.clone(), kho_pin: self.kho_pin.clone(), license: self.license.clone(), thumbprint: thumbprint.to_owned(), nho_pin, chuoi_them }
    }

    /// Token của chứng thư đang chọn đã được mở khoá (kết nối từ popup, hoặc từ lần ký trước).
    pub(crate) fn da_ket_noi(&self) -> bool {
        self.chay.khoa.is_some() && self.chay.tp_khoa.is_some() && self.chay.tp_khoa.as_deref() == self.chung_thu.chung_thu_chon().map(|c| c.thumbprint.as_str())
    }

    pub(crate) fn dang_ket_noi(&self) -> bool {
        self.chay.ket_noi.is_some()
    }

    /// Mở khoá token của chứng thư đang chọn ở luồng nền. `pin`: mã vừa nhập trong popup (token tự hỏi PIN thì
    /// không cần). PIN sai thì báo lỗi trong popup, không tự hỏi lại.
    pub(super) fn ket_noi(&mut self, pin: Option<Zeroizing<String>>, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let Some(ct) = self.chung_thu.chung_thu_chon().cloned() else {
            self.chay.loi_ket_noi = Some("Chưa chọn chứng thư ký được.".to_owned());
            return;
        };
        if self.dang_ket_noi() {
            return;
        }
        let nen = self.nen(nguon, &ct.thumbprint, cfg.nho_pin);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let da_hoi = std::cell::Cell::new(false);
            let hoi = || if da_hoi.replace(true) { None } else { pin.clone() };
            let _ = tx.send(mo_khoa(&YeuCauMoKhoa { nguon: nen.nguon.as_ref(), kho_pin: nen.kho_pin.as_ref(), thumbprint: &nen.thumbprint, nho_pin: nen.nho_pin, hoi_pin: &hoi }));
        });
        self.chay.loi_ket_noi = None;
        self.chay.ket_noi = Some(DangKetNoi { nhan: rx, thumbprint: ct.thumbprint });
    }

    /// Bỏ khoá đang giữ: lần ký sau phải kết nối lại.
    pub(super) fn ngat_ket_noi(&mut self) {
        self.chay.khoa = None;
        self.chay.tp_khoa = None;
        self.chay.ket_noi = None;
    }

    fn nhan_ket_noi(&mut self, nguon: &Arc<dyn NguonKhoa>) {
        let Some(k) = &self.chay.ket_noi else { return };
        let kq = match k.nhan.try_recv() {
            Ok(kq) => kq,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(LoiKy::new(ErrorCode::SignFailed, "Việc kết nối token bị gián đoạn. Thử lại.")),
        };
        let Some(k) = self.chay.ket_noi.take() else { return };
        match kq {
            Ok(da_mo) => {
                self.chay.khoa = Some(da_mo.khoa.clone());
                self.chay.tp_khoa = Some(k.thumbprint);
                self.bao(da_mo.canh_bao.unwrap_or_else(|| "Đã kết nối token".to_owned()));
                if let Some(yc) = self.chay.ky_sau_ket_noi.take() {
                    self.hop_dau = false;
                    self.khoi_dong_lo_voi_khoa(yc, da_mo.khoa, nguon, false);
                }
            }
            Err(e) if e.code == ErrorCode::PinIncorrect => {
                self.chay.loi_ket_noi = Some(format!("{}. Hết số lần thử thì token bị khoá, phải nhờ nơi cấp mở khoá.", e.message.trim_end_matches('.')));
            }
            Err(e) => self.chay.loi_ket_noi = Some(e.message),
        }
    }

    /// Khởi động lô với khoá đã mở (đã kết nối từ trước, hoặc ký lại không dấu thời gian).
    fn khoi_dong_lo_voi_khoa(&mut self, yc: YeuCauLo, khoa: Arc<dyn SigningKey>, nguon: &Arc<dyn NguonKhoa>, mien_luot: bool) {
        let Some(ct) = self.chung_thu.chung_thu_chon().cloned() else { return };
        let (tx, rx) = mpsc::channel();
        let nen = self.nen(nguon, &ct.thumbprint, false);
        let yc_giu = yc.clone();
        std::thread::spawn(move || dua_vao_lo(&tx, yc, khoa, &nen, mien_luot));
        self.chay.mo = Some(DangMo { nhan: rx, tiep: false, thumbprint: ct.thumbprint.clone(), nho_pin: false, yc: Some(yc_giu), da_huy: false, tom_tat: TomTatChungThu::tu(&ct) });
    }

    /// Nhận tin từ luồng nền mở khoá và sự kiện của lô.
    pub(super) fn nhan_chay(&mut self, ctx: &egui::Context, nguon: &Arc<dyn NguonKhoa>, cfg: &mut CauHinhKySo) {
        let _ = ctx;
        if std::mem::take(&mut self.chay.mo_khoa_cho) {
            if let Some(yc) = self.chay.yc_cho.take() {
                let tp = self.chung_thu.chon.clone().unwrap_or_default();
                match self.chay.khoa.clone().filter(|_| self.da_ket_noi()) {
                    // Đã kết nối: ký luôn bằng khoá đang giữ
                    Some(khoa) => self.khoi_dong_lo_voi_khoa(yc, khoa, nguon, false),
                    // App phải hỏi PIN mà chưa có PIN đã lưu: mở popup để nhập PIN và kết nối, xong thì ký tiếp
                    None if nguon.cach_nhap_pin(&tp) == CachNhapPin::App && self.kho_pin.doc(&tp).is_none() => {
                        self.chay.ky_sau_ket_noi = Some(yc);
                        self.chay.loi_ket_noi = None;
                        self.hop_dau = true;
                    }
                    // Token tự hỏi PIN, hoặc đã có PIN lưu: mở khoá rồi chạy
                    None => self.khoi_dong_mo(Some(yc), false, cfg, nguon),
                }
            }
        }
        self.nhan_ket_noi(nguon);
        self.nhan_tin_mo(nguon, cfg);
        self.nhan_su_kien();
    }

    fn nhan_tin_mo(&mut self, nguon: &Arc<dyn NguonKhoa>, cfg: &CauHinhKySo) {
        loop {
            let Some(mo) = &self.chay.mo else { return };
            let tin = match mo.nhan.try_recv() {
                Ok(t) => t,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    // Luồng kết thúc không báo (đã gửi hết tin): với `tiep` là xong; ngược lại là bị gián đoạn.
                    let tiep = mo.tiep;
                    self.chay.mo = None;
                    if !tiep && self.chay.lo.is_none() && self.chay.hop_license.is_none() && self.chay.pin.is_none() {
                        self.chay.loi = Some("Việc mở khoá token bị gián đoạn. Thử ký lại.".to_owned());
                    }
                    return;
                }
            };
            match tin {
                Tin::HoiPin(tra_loi) => {
                    let so_file = self.chay.lo.as_ref().map_or_else(|| self.chay.yc_cho.as_ref().map(|y| y.files.len()).or_else(|| self.chay.mo.as_ref().and_then(|m| m.yc.as_ref().map(|y| y.files.len()))).unwrap_or(0), |l| l.tong.saturating_sub(l.ok + l.loi));
                    let tom_tat = self.chay.mo.as_ref().map(|m| m.tom_tat.clone());
                    if let Some(tt) = tom_tat {
                        self.chay.pin = Some(HopPin::moi(tra_loi, tt, so_file, cfg.nho_pin, self.chay.pin_sai.take()));
                    }
                }
                Tin::DaMo { khoa, canh_bao } => {
                    self.chay.khoa = Some(khoa.clone());
                    self.chay.tp_khoa = self.chay.mo.as_ref().map(|m| m.thumbprint.clone());
                    if let Some(c) = canh_bao {
                        self.bao(c);
                    }
                    if self.chay.mo.as_ref().is_some_and(|m| m.tiep) {
                        if let Some(l) = &self.chay.lo {
                            l.dk.tiep_tuc_voi_khoa(khoa);
                        }
                        self.chay.mo = None;
                        return;
                    }
                }
                Tin::Loi(e) => {
                    let Some(mo) = self.chay.mo.take() else { return };
                    self.chay.pin = None;
                    if mo.da_huy {
                        return;
                    }
                    let app_hoi = nguon.cach_nhap_pin(&mo.thumbprint) == CachNhapPin::App || mo.nho_pin;
                    if e.code == ErrorCode::PinIncorrect && app_hoi {
                        // PIN sai: hỏi lại, kèm lý do; PIN đã lưu (nếu có) đã bị lõi xoá
                        self.chay.pin_sai = Some(e.message);
                        let (yc, tiep) = (mo.yc, mo.tiep);
                        self.khoi_dong_mo(yc, tiep, cfg, nguon);
                    } else {
                        self.chay.loi = Some(e.message);
                    }
                    return;
                }
                Tin::Lo(lo) => {
                    let mo = self.chay.mo.take();
                    let yc = mo.and_then(|m| m.yc).or_else(|| self.chay.lo.as_ref().map(|l| l.yc.clone()));
                    if let Some(yc) = yc {
                        let (ok_truoc, tong_goc, luot) = self.chay.ky_lai.take().unwrap_or((0, yc.files.len(), 1));
                        self.chay.lo = Some(DangChay { nhan: lo.nhan, dk: lo.dieu_khien, tong: yc.files.len(), yc, ok: 0, loi: 0, vua_xong: String::new(), co_tsa: None, tam_dung: None, ket_thuc: None, bang: Vec::new(), dong_sau: false, loi_i: Vec::new(), ok_truoc, tong_goc, luot, bat_dau: Instant::now() });
                    }
                    return;
                }
                Tin::HetLuot(qd) => {
                    let mo = self.chay.mo.take();
                    self.chay.hop_license = Some(HopLicense::moi(qd));
                    self.chay.yc_cho = mo.and_then(|m| m.yc);
                    return;
                }
            }
        }
    }

    /// Áp sự kiện của lô vào danh sách file và số đếm của hộp tiến độ.
    fn nhan_su_kien(&mut self) {
        let mut ket_thuc = false;
        loop {
            let Some(lo) = &mut self.chay.lo else { return };
            let su_kien = match lo.nhan.try_recv() {
                Ok(s) => s,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if lo.ket_thuc.is_none() {
                        lo.ket_thuc = Some(TongKet { tong: lo.tong, ok: lo.ok, loi: lo.loi, chua_ky: lo.tong.saturating_sub(lo.ok + lo.loi), da_dung: true, rut_token: false, thoi_gian: Duration::ZERO, thu_muc_ra: None, co_tsa: false, ghi_chu_gio: None, loi_chung: Some("Lô ký bị gián đoạn.".to_owned()), can_hoi_khong_tsa: false });
                    }
                    break;
                }
            };
            match su_kien {
                SuKien::BatDau { tong, thu_muc_ra, co_tsa, .. } => {
                    lo.tong = tong;
                    lo.co_tsa = Some(co_tsa);
                    if thu_muc_ra.is_some() {
                        self.chay.thu_muc_ra = thu_muc_ra;
                    }
                }
                SuKien::Xong { i, ten, ra, .. } => {
                    lo.ok += 1;
                    if let Some(nguon) = lo.yc.files.get(i) {
                        self.chay.ra_moi.push((nguon.clone(), ra));
                    }
                    lo.vua_xong = ten;
                    if let Some(m) = self.chay.map.get(i).and_then(|&k| self.ds.get_mut(k)) {
                        m.tt = TrangThaiFile::Xong;
                        m.chon = false;
                    }
                }
                SuKien::Loi { i, ten, chu, chua_ky } => {
                    if !chua_ky {
                        lo.loi += 1;
                        lo.loi_i.push(i);
                        if let Some(m) = self.chay.map.get(i).and_then(|&k| self.ds.get_mut(k)) {
                            m.tt = TrangThaiFile::Loi(chu.clone());
                        }
                    }
                    lo.bang.push((ten, chu, chua_ky));
                }
                SuKien::TamDung(ly_do) => lo.tam_dung = Some(ly_do),
                SuKien::TiepTuc => lo.tam_dung = None,
                SuKien::KetThuc(tk) => {
                    if tk.thu_muc_ra.is_some() {
                        self.chay.thu_muc_ra = tk.thu_muc_ra.clone();
                    }
                    lo.ket_thuc = Some(tk);
                    ket_thuc = true;
                    break;
                }
            }
        }
        if ket_thuc {
            // Ký xong (kể cả lượt ký lại): đưa các file vừa ký vào danh sách và chuyển sang xem bản đã ký
            self.lam_moi_sau_ky();
        }
        if ket_thuc && self.chay.lo.as_ref().is_some_and(|l| l.dong_sau) {
            let (ok, loi) = self.chay.lo.as_ref().map_or((0, 0), |l| (l.ok, l.loi));
            self.chay.lo = None;
            self.chay.khoa = None;
            self.bao(format!("Đã dừng: {ok} file đã ký, {loi} lỗi"));
        }
    }

    /// Mọi hộp thoại của việc chạy: trùng tên, license, PIN, lỗi, tiến độ / kết quả.
    pub(super) fn cac_hop(&mut self, ctx: &egui::Context, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        self.hop_trung_ten(ctx);
        self.hop_license_ky(ctx);
        self.hop_loi(ctx);
        self.hop_pin(ctx, cfg);
        self.hop_dang_mo(ctx);
        self.hop_tien_do(ctx, cfg, nguon);
    }

    fn hop_trung_ten(&mut self, ctx: &egui::Context) {
        let Some(ke) = &self.chay.trung else { return };
        let so_trung = ke.iter().filter(|k| k.da_co).count();
        let mut chon: Option<Option<XuLyTrung>> = None;
        kh::hop(ctx, "ks_trung_ten", 440.0, "File kết quả đã có", |ui| {
            kh::than_chu(ui, &format!("Đã có {so_trung} file kết quả trùng tên trong thư mục ra. *Giữ cả hai* thêm (1), (2)… vào tên file mới; *Ghi đè* thay bản đã ký trước (không bao giờ đụng file gốc)."));
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kieu::nut(ui, None, "Ghi đè", KieuNut::Thuong, true).clicked() {
                        chon = Some(Some(XuLyTrung::GhiDe));
                    }
                    if kieu::nut(ui, None, "Giữ cả hai", KieuNut::Chinh, true).clicked() {
                        chon = Some(Some(XuLyTrung::GiuCaHai));
                    }
                    if kieu::nut(ui, None, "Huỷ", KieuNut::Thuong, true).clicked() {
                        chon = Some(None);
                    }
                });
            });
        });
        let Some(c) = chon else { return };
        self.chay.trung = None;
        match (c, self.chay.yc_cho.take()) {
            (Some(x), Some(mut yc)) => {
                yc.ra.trung = x;
                self.sau_trung_ten(yc);
            }
            _ => self.chay.map.clear(),
        }
    }

    fn hop_license_ky(&mut self, ctx: &egui::Context) {
        let Some(h) = &mut self.chay.hop_license else { return };
        match h.ve(ctx, &self.license) {
            KetQuaHop::Mo => {}
            KetQuaHop::Dong => {
                self.chay.hop_license = None;
                self.chay.yc_cho = None;
            }
            KetQuaHop::DuocChay => {
                self.chay.hop_license = None;
                if let Some(yc) = self.chay.yc_cho.take() {
                    self.sau_trung_ten(yc);
                }
            }
        }
    }

    fn hop_loi(&mut self, ctx: &egui::Context) {
        let Some(loi) = &self.chay.loi else { return };
        let mut dong = false;
        kh::hop(ctx, "ks_loi", 440.0, "Không ký được", |ui| {
            kh::than_chu(ui, loi);
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kieu::nut(ui, None, "Đóng", KieuNut::Chinh, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        dong = true;
                    }
                });
            });
        });
        if dong {
            self.chay.loi = None;
        }
    }

    fn hop_pin(&mut self, ctx: &egui::Context, cfg: &mut CauHinhKySo) {
        let Some(h) = &mut self.chay.pin else { return };
        match hop_pin::ve(ctx, h) {
            KetQuaPin::Mo => {}
            KetQuaPin::Huy => {
                if let Some(h) = self.chay.pin.take() {
                    let _ = h.tra_loi.send(None);
                }
                if let Some(m) = &mut self.chay.mo {
                    m.da_huy = true;
                }
            }
            KetQuaPin::Ky => {
                if let Some(mut h) = self.chay.pin.take() {
                    if cfg.nho_pin != h.nho {
                        cfg.nho_pin = h.nho;
                        self.cfg_doi = true;
                    }
                    if let Some(m) = &mut self.chay.mo {
                        m.nho_pin = h.nho;
                    }
                    let pin = std::mem::replace(&mut h.buf, Zeroizing::new(String::new()));
                    let _ = h.tra_loi.send(Some(pin));
                }
            }
        }
    }

    /// Đang mở khoá mà chưa có hộp PIN (middleware của token hỏi riêng, hoặc đang ký thử).
    fn hop_dang_mo(&mut self, ctx: &egui::Context) {
        let Some(mo) = &self.chay.mo else { return };
        if self.chay.pin.is_some() || mo.tiep {
            return;
        }
        kh::hop(ctx, "ks_dang_mo", 380.0, "Đang chuẩn bị ký", |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.add(egui::Label::new(RichText::new("Đang mở khoá token và ký thử. Nếu token hiện hộp nhập mã PIN riêng, hãy nhập ở đó.").font(font(13.5, false)).color(kieu::CHU)).wrap());
                });
            });
        });
    }

    /// Hộp tiến độ / kết quả của lần ký, gọn và không có bảng: trạng thái + phần trăm, file đang ký, một thanh tiến độ
    /// thẳng liền (xanh = đã ký, đỏ nối tiếp = lỗi), ba con số, và chỉ nêu tên các file lỗi / chưa ký kèm lý do. Lượt
    /// "Ký lại file lỗi" vẫn thuộc lần ký này nên các con số cộng dồn trên tổng số file ban đầu.
    fn hop_tien_do(&mut self, ctx: &egui::Context, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let Some(lo) = &self.chay.lo else { return };
        let tong = lo.tong_goc.max(lo.ok_truoc + lo.ok + lo.loi);
        let (ok, loi) = (lo.ok_truoc + lo.ok, lo.loi);
        let da = ok + loi;
        let con_lai = tong.saturating_sub(da);
        let phan = |n: usize| if tong == 0 { 0.0 } else { n as f32 / tong as f32 };
        let rut_token = lo.tam_dung == Some(LyDoTamDung::RutToken);
        let loi_chung = lo.ket_thuc.as_ref().and_then(|t| t.loi_chung.clone());
        let xong = lo.ket_thuc.is_some();
        // Dòng trạng thái (chữ hoa nhỏ) và màu của nó, màu phần đã ký trên thanh
        let (trang_thai, mau_tt, mau_ky) = match (&lo.ket_thuc, lo.tam_dung) {
            (Some(_), _) if loi_chung.is_some() => ("KHÔNG KÝ ĐƯỢC", kieu::DO_DAM, kieu::DO),
            (Some(t), _) if t.da_dung || con_lai > 0 => ("ĐÃ DỪNG KÝ", kieu::CHU_PHU, kieu::XANH_LA),
            (Some(_), _) if loi == 0 => ("KÝ SỐ XONG", Color32::from_rgb(0x1E, 0x4F, 0x18), kieu::XANH_LA),
            (Some(_), _) => ("KÝ XONG, CÓ FILE LỖI", Color32::from_rgb(0x1E, 0x4F, 0x18), kieu::XANH_LA),
            (None, Some(LyDoTamDung::RutToken)) => ("MẤT KẾT NỐI TOKEN", kieu::DO_DAM, kieu::CAM),
            (None, Some(LyDoTamDung::NguoiDung)) => ("ĐANG TẠM DỪNG", kieu::CHU_PHU, kieu::CHU_MO),
            (None, None) if lo.luot > 1 => ("ĐANG KÝ LẠI FILE LỖI", kieu::XANH_CHU, kieu::XANH),
            (None, None) => ("ĐANG KÝ SỐ", kieu::XANH_CHU, kieu::XANH),
        };
        // Dòng chính: đang ký thì là tên file đang ký (token ký từng file một nên đó là file kế tiếp của lượt này)
        let ten_dang_ky = lo.yc.files.get(lo.ok + lo.loi).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let dong_chinh = if xong {
            let mut c = format!("{ok} file đã ký");
            if loi > 0 {
                c += &format!(" · {loi} lỗi");
            }
            if con_lai > 0 {
                c += &format!(" · {con_lai} chưa ký");
            }
            c
        } else {
            ten_dang_ky.unwrap_or_else(|| "Đang hoàn tất…".to_owned())
        };
        let mm_ss = |g: u64| format!("{:02}:{:02}", g / 60, g % 60);
        let da_chay = lo.bat_dau.elapsed().as_secs();
        let dong_phu = match &lo.ket_thuc {
            Some(t) => {
                let tsa = match lo.co_tsa {
                    Some(true) => " · có dấu thời gian",
                    Some(false) => " · không có dấu thời gian",
                    None => "",
                };
                format!("Hết {}{tsa}", mm_ss(t.thoi_gian.as_secs().max(1)))
            }
            None => {
                let lam_duoc = lo.ok + lo.loi;
                let con = if lam_duoc > 0 && !rut_token && lo.tam_dung.is_none() { format!(" · còn khoảng {}", mm_ss(da_chay * (lo.tong.saturating_sub(lam_duoc)) as u64 / lam_duoc as u64)) } else { String::new() };
                format!("{}File {}/{tong} · đã chạy {}{con}", if lo.luot > 1 { "Ký lại · " } else { "" }, (da + 1).min(tong), mm_ss(da_chay))
            }
        };
        let nguoi_ky = self.nguoi_xem().ten;
        let ky_lai_duoc = xong && loi_chung.is_none() && !lo.loi_i.is_empty() && self.chay.khoa.is_some();
        let so_loi_ky_lai = lo.loi_i.len();
        let mut viec = ViecTienDo::Khong;
        let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, kieu::VIEN_KHUNG)).corner_radius(16).shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(56) });
        egui::Modal::new(egui::Id::NULL.with("ks_tien_do")).frame(khung).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
            kieu::ap_kieu(ui);
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 14 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trang_thai).font(font(11.5, true)).color(mau_tt));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if loi_chung.is_none() {
                            ui.label(RichText::new(format!("{:.0}%", phan(da) * 100.0)).font(font(15.0, true)).color(kieu::CHU));
                        }
                    });
                });
                if loi_chung.is_none() {
                    ui.add(egui::Label::new(RichText::new(&dong_chinh).font(font(16.0, true)).color(kieu::CHU)).truncate()).on_hover_text(&dong_chinh);
                    thanh_tien_do(ui, phan(ok), phan(loi), mau_ky);
                    ui.add(egui::Label::new(RichText::new(dong_phu).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate());
                    ba_con_so(ui, ok, con_lai, loi, &nguoi_ky);
                }
                if let Some(t) = &lo.ket_thuc {
                    if let Some(chu) = &t.loi_chung {
                        kieu::hop_bao(ui, "canh_bao", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[(chu, false)], kieu::DO_DAM));
                        if t.can_hoi_khong_tsa {
                            ui.add(egui::Label::new(RichText::new("Ký không có dấu thời gian thì chữ ký vẫn đúng nhưng không chứng minh được thời điểm ký; nhiều nơi nhận văn bản sẽ không chấp nhận. Chỉ ký khi chắc chắn cần.").font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
                        }
                    }
                    if let Some(g) = &t.ghi_chu_gio {
                        kieu::hop_bao(ui, "canh_bao", kieu::VANG_NEN, kieu::VANG_VIEN, kieu::CAM, kieu::doan(&[(g, false)], kieu::CAM_CHU));
                    }
                } else if rut_token {
                    kieu::hop_bao(ui, "token", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Token đã bị rút ra", true), (" (hoặc không phản hồi) khi đang ký. ", false), (&format!("{ok} file đã ký giữ nguyên; file đang ký không bị ghi dở."), false)], kieu::DO_DAM));
                    ui.add(egui::Label::new(RichText::new(format!("Cắm lại token rồi bấm Ký tiếp: chỉ ký {con_lai} file còn lại, có thể phải nhập PIN lại. Lần ký này chỉ tính 1 lượt dù ký tiếp.")).font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
                }
                if !lo.bang.is_empty() {
                    khung_file_loi(ui, &lo.bang);
                }
            });
            kh::ke_ngang(ui, kieu::VIEN_NHAT);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ky_lai_duoc && kieu::nut(ui, None, &format!("Ký lại file lỗi ({so_loi_ky_lai})"), KieuNut::Thuong, true).on_hover_text("Ký lại các file lỗi; vẫn thuộc lần ký này, không tính thêm lượt").clicked() {
                        viec = ViecTienDo::KyLai;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match (&lo.ket_thuc, lo.tam_dung) {
                        (Some(t), _) if t.can_hoi_khong_tsa => {
                            if kieu::nut(ui, None, "Ký không có dấu thời gian", KieuNut::Chinh, true).clicked() {
                                viec = ViecTienDo::KyKhongTsa;
                            }
                            if kieu::nut(ui, None, "Huỷ", KieuNut::Thuong, true).clicked() {
                                viec = ViecTienDo::Dong;
                            }
                        }
                        (Some(_), _) => {
                            if kieu::nut(ui, None, "Đóng", KieuNut::Chinh, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                viec = ViecTienDo::Dong;
                            }
                            let co_ra = ok > 0 && self.chay.thu_muc_ra.as_ref().is_some_and(|p| p.is_dir());
                            if ui.add_enabled_ui(co_ra, |ui| kieu::nut_mau(ui, "thu_muc", kieu::VANG_THU_MUC, "Mở thư mục").on_hover_text("Mở thư mục kết quả")).inner.clicked() {
                                viec = ViecTienDo::MoThuMuc;
                            }
                        }
                        (None, Some(LyDoTamDung::RutToken)) => {
                            let dang_mo = self.chay.mo.is_some();
                            if kieu::nut(ui, Some("ky"), &format!("Ký tiếp {con_lai} file"), KieuNut::Chinh, !dang_mo).clicked() {
                                viec = ViecTienDo::KyTiep;
                            }
                            if kieu::nut(ui, None, "Đóng", KieuNut::Thuong, true).clicked() {
                                viec = ViecTienDo::DungVaDong;
                            }
                        }
                        (None, Some(LyDoTamDung::NguoiDung)) => {
                            if kieu::nut(ui, None, "Tiếp tục", KieuNut::Chinh, true).clicked() {
                                viec = ViecTienDo::TiepTuc;
                            }
                            if kieu::nut(ui, None, "Dừng", KieuNut::Thuong, true).on_hover_text("Dừng hẳn; file đã ký vẫn giữ").clicked() {
                                viec = ViecTienDo::Dung;
                            }
                        }
                        (None, None) => {
                            if kieu::nut(ui, None, "Tạm dừng", KieuNut::Chinh, true).on_hover_text("Ký xong file đang dở rồi mới dừng").clicked() {
                                viec = ViecTienDo::TamDung;
                            }
                            if kieu::nut(ui, None, "Dừng", KieuNut::Thuong, true).on_hover_text("Dừng hẳn; file đã ký vẫn giữ").clicked() {
                                viec = ViecTienDo::Dung;
                            }
                        }
                    });
                });
            });
        });
        // Đồng hồ "đã chạy" tự nhảy khi đang ký
        if !xong {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        self.lam_viec_tien_do(viec, cfg, nguon);
    }

    fn lam_viec_tien_do(&mut self, viec: ViecTienDo, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        match viec {
            ViecTienDo::Khong => {}
            ViecTienDo::TamDung => {
                if let Some(l) = &self.chay.lo {
                    l.dk.tam_dung();
                }
            }
            ViecTienDo::TiepTuc => {
                if let Some(l) = &self.chay.lo {
                    l.dk.tiep_tuc();
                }
            }
            ViecTienDo::Dung => {
                if let Some(l) = &mut self.chay.lo {
                    l.dk.dung();
                    l.dong_sau = false;
                }
            }
            ViecTienDo::DungVaDong => {
                if let Some(l) = &mut self.chay.lo {
                    l.dk.dung();
                    l.dong_sau = true;
                }
            }
            ViecTienDo::KyTiep => self.khoi_dong_mo(None, true, cfg, nguon),
            ViecTienDo::MoThuMuc => {
                if let Some(p) = self.chay.thu_muc_ra.as_ref().filter(|p| p.is_dir()) {
                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(p);
                }
            }
            ViecTienDo::Dong => {
                // Lô xong bình thường thì giữ kết nối cho lần ký sau (tới khi Ngắt kết nối hoặc đổi thư mục); lô
                // hỏng cả loạt hay mất token thì bỏ khoá để lần sau kết nối lại.
                let hong = self.chay.lo.as_ref().is_some_and(|l| l.tam_dung == Some(LyDoTamDung::RutToken) || l.ket_thuc.as_ref().is_none_or(|t| t.loi_chung.is_some()));
                self.chay.lo = None;
                if hong {
                    self.ngat_ket_noi();
                }
            }
            ViecTienDo::KyLai => {
                // Ký lại các file lỗi của lần ký này: chỉ đưa các file đó vào một lượt mới, các con số cộng dồn tiếp.
                // Lần ký đã có file ký được thì đã tính lượt rồi, lượt ký lại không đặt thêm.
                let Some(khoa) = self.chay.khoa.clone() else { return };
                let Some(l) = self.chay.lo.take() else { return };
                let files: Vec<PathBuf> = l.loi_i.iter().filter_map(|i| l.yc.files.get(*i).cloned()).collect();
                if files.is_empty() {
                    self.chay.lo = Some(l);
                    return;
                }
                self.chay.map = l.loi_i.iter().filter_map(|i| self.chay.map.get(*i).copied()).collect();
                let da_ky = l.ok_truoc + l.ok;
                self.chay.ky_lai = Some((da_ky, l.tong_goc, l.luot + 1));
                let mut yc = l.yc;
                yc.files = files;
                self.khoi_dong_lo_voi_khoa(yc, khoa, nguon, da_ky > 0);
            }
            ViecTienDo::KyKhongTsa => {
                let yc = self.chay.lo.take().map(|l| l.yc);
                if let (Some(mut yc), Some(khoa)) = (yc, self.chay.khoa.clone()) {
                    yc.cho_phep_khong_tsa = true;
                    self.khoi_dong_lo_voi_khoa(yc, khoa, nguon, false);
                } else {
                    self.chay.khoa = None;
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViecTienDo {
    Khong,
    TamDung,
    TiepTuc,
    Dung,
    DungVaDong,
    KyTiep,
    MoThuMuc,
    Dong,
    KyKhongTsa,
    KyLai,
}

/// Thanh tiến độ thẳng, liền, cao 6: phần `ky` (tỉ lệ đã ký) màu `mau_ky`, nối tiếp là phần `loi` màu đỏ.
fn thanh_tien_do(ui: &mut egui::Ui, ky: f32, loi: f32, mau_ky: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(0xE8, 0xEA, 0xED));
    let (ky, loi) = (ky.clamp(0.0, 1.0), loi.clamp(0.0, 1.0));
    let x_ky = r.left() + r.width() * ky;
    let x_loi = (x_ky + r.width() * loi).min(r.right());
    // Vẽ phần đỏ trước (bo tròn cả thanh tới mép phải của nó), phần đã ký đè lên: chỗ nối giữa hai màu thẳng, hai đầu tròn
    if loi > 0.0 {
        p.rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(x_loi, r.bottom())), 3.0, kieu::DO);
    }
    if ky > 0.0 {
        let bo = if loi > 0.0 { egui::CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 } } else { egui::CornerRadius::same(3) };
        p.rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(x_ky.max(r.left() + 5.0), r.bottom())), bo, mau_ky);
    }
}

/// Ba con số viết thành chữ trên một dòng (chấm màu · số · nhãn), bên phải là tên người ký.
fn ba_con_so(ui: &mut egui::Ui, ok: usize, con: usize, loi: usize, nguoi_ky: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let muc = |ui: &mut egui::Ui, mau: Color32, so: usize, nhan: &str, do_chu: bool| {
            let (c, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(c.center(), 4.0, mau);
            let mau_chu = if do_chu { kieu::DO_DAM } else { kieu::CHU };
            ui.label(RichText::new(so.to_string()).font(font(12.5, true)).color(mau_chu));
            ui.label(RichText::new(nhan).font(font(12.5, false)).color(if do_chu { kieu::DO_DAM } else { kieu::CHU_VUA }));
            ui.add_space(9.0);
        };
        muc(ui, kieu::XANH_LA, ok, "đã ký", false);
        muc(ui, kieu::VIEN, con, "chưa ký", false);
        muc(ui, kieu::DO, loi, "lỗi", loi > 0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(nguoi_ky).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate()).on_hover_text("Chứng thư đang dùng để ký");
        });
    });
}

/// Khung đỏ nhạt chỉ nêu các file lỗi / chưa ký: chấm · tên · lý do (rê chuột xem đủ lý do).
fn khung_file_loi(ui: &mut egui::Ui, bang: &[(String, String, bool)]) {
    egui::Frame::new().fill(Color32::from_rgb(0xFD, 0xF1, 0xF0)).stroke(Stroke::new(1.0, Color32::from_rgb(0xF3, 0xC6, 0xC1))).corner_radius(10).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(96.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(7.0, 4.0);
            for (ten, chu, chua_ky) in bang {
                ui.horizontal(|ui| {
                    let (o, _) = ui.allocate_exact_size(egui::vec2(6.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(o.center(), 3.0, if *chua_ky { kieu::CAM } else { kieu::DO });
                    let rong_ten = (ui.available_width() * 0.45).max(60.0);
                    let g = crate::app::trang_chu::cat(ui.painter(), ten, font(12.5, true), kieu::CHU, rong_ten, false);
                    let (o_ten, ph) = ui.allocate_exact_size(g.size(), Sense::hover());
                    ui.painter().galley(o_ten.min, g, Color32::PLACEHOLDER);
                    ph.on_hover_text(ten);
                    ui.add(egui::Label::new(RichText::new(chu).font(font(12.5, false)).color(kieu::DO_DAM)).truncate()).on_hover_text(chu);
                });
            }
        });
    });
}
