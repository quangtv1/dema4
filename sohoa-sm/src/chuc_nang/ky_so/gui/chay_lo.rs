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
use crate::chuc_nang::ky_so::core::lo::mo_khoa::{mo_khoa, YeuCauMoKhoa};
use crate::chuc_nang::ky_so::core::lo::dung_luong::{self, ThieuCho};
use crate::chuc_nang::ky_so::core::lo::nhat_ky::{NhatKyLo, TrangThaiNk};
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
impl DangMo {
    /// Mở khoá chỉ để kết nối token: không có lô nào chờ chạy và không phải tiếp tục lô đang tạm dừng.
    fn chi_ket_noi(&self) -> bool {
        self.yc.is_none() && !self.tiep
    }
}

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
    /// File lỗi / chưa ký của lượt này.
    bang: Vec<DongLoi>,
    /// Đường dẫn các file PDF hỏng (ký lại cũng không được), để chép danh sách đi kiểm tra.
    hong: Vec<PathBuf>,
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
    /// Đang tạm dừng từ lúc nào; tổng thời gian đã tạm dừng của lượt này (không tính vào thời gian ký).
    tam_tu: Option<Instant>,
    da_tam: Duration,
}

impl DangChay {
    /// Thời gian ký thực của lượt này: từ lúc bắt đầu, trừ các lần tạm dừng (chờ cắm token, dọn ổ đầy, bấm Tạm dừng).
    fn chay_thuc(&self) -> Duration {
        let dang_tam = self.tam_tu.map_or(Duration::ZERO, |t| t.elapsed());
        self.bat_dau.elapsed().saturating_sub(self.da_tam + dang_tam)
    }

    /// Thời gian của lượt này: lô đã kết thúc thì lấy số của lõi (đã trừ tạm dừng), đang chạy thì đếm tại chỗ.
    fn thoi_gian(&self) -> Duration {
        self.ket_thuc.as_ref().map_or_else(|| self.chay_thuc(), |t| t.thoi_gian)
    }
}

/// Thời lượng dễ đọc: "07:05" dưới 1 giờ, "20:34:56" từ 1 giờ.
pub(super) fn tg(giay: u64) -> String {
    let (h, m, s) = (giay / 3600, giay / 60 % 60, giay % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Một dòng trong khung file lỗi / chưa ký của hộp kết quả.
#[derive(Debug)]
pub(super) struct DongLoi {
    ten: String,
    ly_do: String,
    chua_ky: bool,
    /// Lỗi nằm ở chính file PDF: ký lại cũng không được.
    hong: bool,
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
    /// Lúc kết nối, token này có mã PIN lưu trong kho. Sau đó PIN bị xoá (nút Quên PIN, hoặc Xoá PIN đã lưu ở Cấu
    /// hình) thì phải ngắt kết nối, nếu không khoá đang giữ vẫn ký được mà không hỏi lại PIN.
    co_pin_luc_ket_noi: bool,
    hop_license: Option<HopLicense>,
    loi: Option<String>,
    /// Lý do PIN trước đó không đúng, hiện ở hộp PIN lần sau.
    pin_sai: Option<String>,
    thu_muc_ra: Option<PathBuf>,
    /// Đã qua trùng tên và kiểm lượt: khung hình sau mở khoá và chạy.
    mo_khoa_cho: bool,
    /// Thư mục / file đang mở trên màn lúc bấm Ký số (ghi vào nhật ký lô).
    pub(super) nguon_man: Option<PathBuf>,
    /// Nhật ký của lần ký đang chạy / vừa chạy (ghi xuống đĩa sau mỗi file).
    nhat_ky: Option<NhatKyLo>,
    nhat_ky_doi: bool,
    /// Lần ghi nhật ký gần nhất (ghi tối đa mỗi giây một lần khi đang ký, lô lớn không ghi lại JSON mỗi khung hình).
    nhat_ky_luc: Option<Instant>,
    /// Tổng thời gian trong nhật ký trước lượt đang chạy (cộng thời gian lượt này vào khi ghi).
    nhat_ky_giay_truoc: u64,
    /// Lần bấm Ký số vừa rồi bắt đầu một lần ký mới (không phải ký lại / ký tiếp): lô kế tiếp mở nhật ký mới.
    nhat_ky_moi: bool,
    /// Lần ký trước chưa xong, đang hỏi người dùng có ký tiếp không.
    pub(super) hoi_tiep: Option<NhatKyLo>,
    /// Người dùng chọn ký tiếp lần ký trước: chờ danh sách file nạp xong để chọn lại các file còn lại, rồi dùng cho lần
    /// bấm Ký số kế tiếp (vị trí dấu, sửa trang, không tính thêm lượt). Chỉ bỏ khi lô thật sự chạy, nên huỷ giữa chừng
    /// (PIN sai, chưa cắm token) rồi bấm lại vẫn ký tiếp đúng.
    pub(super) tiep_lo: Option<NhatKyLo>,
    /// Ổ lưu kết quả không đủ / sát nút chỗ cho lô vừa bấm: hỏi Vẫn ký / Huỷ (lô chờ trong `yc_cho`).
    thieu_cho: Option<Vec<ThieuCho>>,
    /// Đã chọn lại danh sách theo `tiep_lo` (nạp lại danh sách sau đó không ghi đè lựa chọn của người dùng).
    da_ap_tiep: bool,
    /// Đã đọc nhật ký lô lúc vào màn (mỗi phiên app một lần).
    pub(super) da_kiem_nhat_ky: bool,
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

    /// Lô ký đang ghi file (đã qua bước nhập PIN, chưa kết thúc). Đang chờ nhập PIN / mở khoá token thì chưa có file nào
    /// đang ghi dở nên đóng app không mất gì.
    pub(super) fn dang_ghi_file(&self) -> bool {
        self.lo.as_ref().is_some_and(|l| l.ket_thuc.is_none())
    }

    pub(super) fn co_hop(&self) -> bool {
        self.hoi_tiep.is_some() || self.thieu_cho.is_some() || self.mo.is_some() || self.pin.is_some() || self.lo.is_some() || self.trung.is_some() || self.hop_license.is_some() || self.loi.is_some() || self.mo_khoa_cho
    }

    pub(super) fn can_ve_lai(&self) -> bool {
        self.dang_chay()
    }

    pub(super) fn thu_muc_ra(&self) -> Option<PathBuf> {
        self.thu_muc_ra.clone()
    }

    /// Bỏ mọi trạng thái chạy (mở thư mục khác). Chỉ gọi khi không chạy.
    pub(super) fn dat_lai(&mut self) {
        #[cfg(test)]
        let (thu_khong_tin_cay, chuoi_thu) = (self.thu_khong_tin_cay, std::mem::take(&mut self.chuoi_thu));
        let (da_kiem, hoi_tiep) = (self.da_kiem_nhat_ky, self.hoi_tiep.take());
        *self = Self::default();
        (self.da_kiem_nhat_ky, self.hoi_tiep) = (da_kiem, hoi_tiep);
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
    let lan = if mien_luot || yc.mien_luot { Ok(None) } else { nen.license.bat_dau(ChucNang::KySo).map(Some) };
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
        self.ngat_neu_pin_da_bi_xoa();
        let (map, files): (Vec<usize>, Vec<PathBuf>) = self.ds.iter().enumerate().filter(|(_, m)| self.se_ky(m)).map(|(i, m)| (i, m.f.duong_dan.clone())).unzip();
        let co_file: Vec<(PathBuf, u64)> = map.iter().map(|&i| (self.ds[i].f.duong_dan.clone(), self.ds[i].f.kich_thuoc)).collect();
        self.chay.xem_luc_ky = self.chay.xem.and_then(|i| self.ds.get(i)).map(|m| m.f.duong_dan.clone());
        self.chay.ra_moi.clear();
        // Thư mục đích lấy thẳng từ cấu hình lúc bấm ký (không dựa vào bản sao cập nhật theo khung hình)
        self.thu_muc_dich = super::thu_muc_dich_cua(cfg);
        #[allow(unused_mut)]
        let mut yc = YeuCauLo::moi(files, cfg.clone(), self.tuy_chon_ra(cfg.ra, XuLyTrung::GiuCaHai));
        yc.neo = self.vt.neo_cho(&yc.files);
        yc.sua_trang = self.vt.sua_trang.iter().filter(|(p, _)| yc.files.contains(p)).map(|(p, s)| (p.clone(), s.clone())).collect();
        #[cfg(test)]
        {
            yc.yeu_cau_tin_cay = !self.chay.thu_khong_tin_cay;
        }
        // Ký tiếp lần ký trước (đúng nguồn đó): dùng lại vị trí dấu / sửa trang đã lưu của từng file. Chỉ không tính
        // thêm lượt khi lần trước đã ký được file và mọi file chọn lần này đều là file còn lại của lần đó.
        let nguon_man = self.mot_file.clone().or_else(|| self.goc.clone());
        let tiep = self.chay.tiep_lo.as_mut().filter(|nk| Some(&nk.nguon) == nguon_man.as_ref());
        self.chay.nhat_ky_moi = tiep.is_none();
        if let Some(nk) = tiep {
            let mut tat_ca_con_lai = true;
            for f in &yc.files {
                match nk.muc(f) {
                    Some(m) => {
                        if let Some(neo) = m.neo {
                            yc.neo.insert(f.clone(), neo);
                        }
                        if let Some(sua) = &m.sua_trang {
                            yc.sua_trang.insert(f.clone(), sua.clone());
                        }
                        tat_ca_con_lai &= matches!(&m.tt, TrangThaiNk::Chua | TrangThaiNk::Loi { hong: false, .. });
                    }
                    None => tat_ca_con_lai = false,
                }
            }
            yc.mien_luot = tat_ca_con_lai && nk.so_da_ky() > 0;
        }
        if let Err(e) = yc.kiem_tra() {
            self.chay.loi = Some(e.message);
            return;
        }
        self.chay.map = map;
        self.chay.nguon_man = nguon_man;
        // Ổ lưu kết quả không đủ chỗ cho cả lô: cảnh báo trước (lô lớn có thể chạy hàng giờ mới chạm ổ đầy)
        let thieu = dung_luong::kiem_cho_trong(&co_file, &yc.ra, crate::chuc_nang::scan_canon::core::lo::cho_trong);
        if !thieu.is_empty() {
            self.chay.thieu_cho = Some(thieu);
            self.chay.yc_cho = Some(yc);
            return;
        }
        self.sau_kiem_cho(yc);
    }

    /// Sau bước kiểm chỗ trống: hỏi trùng tên kết quả (nếu có) rồi kiểm lượt.
    fn sau_kiem_cho(&mut self, yc: YeuCauLo) {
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
        // Ký tiếp lần ký đã tính lượt: không cần lượt mới
        let qd = if yc.mien_luot { QuyetDinh::Cho } else { self.license.quyet_dinh(ChucNang::KySo) };
        match qd {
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

    /// Đang mở khoá token chỉ để kết nối (bấm "Kết nối" / "Dùng" ở danh sách chứng thư), không kèm lô ký nào.
    pub(crate) fn dang_ket_noi(&self) -> bool {
        self.chay.mo.as_ref().is_some_and(|m| m.chi_ket_noi())
    }

    /// Kết nối token của chứng thư đang chọn: cùng một đường với lúc bấm Ký số khi chưa kết nối — có PIN đã lưu thì
    /// dùng luôn, app phải hỏi PIN thì hiện hộp nhập PIN (sai thì hỏi lại), token tự hỏi thì chờ hộp của token; lỗi
    /// khác hiện ở hộp báo lỗi.
    pub(super) fn ket_noi(&mut self, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        if self.dang_chay() || self.chay.co_hop() {
            return;
        }
        self.chay.pin_sai = None;
        self.khoi_dong_mo(None, false, cfg, nguon);
    }

    /// Mã PIN đã lưu của token đang kết nối vừa bị xoá: bỏ khoá đang giữ để lần ký tới phải nhập lại PIN.
    pub(super) fn ngat_neu_pin_da_bi_xoa(&mut self) {
        if self.chay.co_pin_luc_ket_noi && self.chay.tp_khoa.as_deref().is_some_and(|tp| !self.kho_pin.co(tp)) {
            self.ngat_ket_noi();
        }
    }

    /// Bỏ khoá đang giữ: lần ký sau phải kết nối lại.
    pub(super) fn ngat_ket_noi(&mut self) {
        self.chay.khoa = None;
        self.chay.tp_khoa = None;
        self.chay.co_pin_luc_ket_noi = false;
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
                match self.chay.khoa.clone().filter(|_| self.da_ket_noi()) {
                    // Đã kết nối: ký luôn bằng khoá đang giữ
                    Some(khoa) => self.khoi_dong_lo_voi_khoa(yc, khoa, nguon, false),
                    // Chưa kết nối: mở khoá (hộp nhập PIN của app, PIN đã lưu, hoặc hộp của token) rồi chạy
                    None => self.khoi_dong_mo(Some(yc), false, cfg, nguon),
                }
            }
        }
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
                    let tom_tat = self.chay.mo.as_ref().map(|m| (m.tom_tat.clone(), m.chi_ket_noi()));
                    if let Some((tt, chi_ket_noi)) = tom_tat {
                        self.chay.pin = Some(HopPin::moi(tra_loi, tt, so_file, cfg.nho_pin, self.chay.pin_sai.take(), chi_ket_noi));
                    }
                }
                Tin::DaMo { khoa, canh_bao } => {
                    self.chay.khoa = Some(khoa.clone());
                    self.chay.tp_khoa = self.chay.mo.as_ref().map(|m| m.thumbprint.clone());
                    self.chay.co_pin_luc_ket_noi = self.chay.tp_khoa.as_deref().is_some_and(|tp| self.kho_pin.co(tp));
                    let co_canh_bao = canh_bao.is_some();
                    if let Some(c) = canh_bao {
                        self.bao(c);
                    }
                    // Chỉ kết nối: xong ở đây, không có lô nào chạy tiếp
                    if self.chay.mo.as_ref().is_some_and(DangMo::chi_ket_noi) {
                        self.chay.mo = None;
                        self.chay.pin = None;
                        if !co_canh_bao {
                            self.bao("Đã kết nối token");
                        }
                        // PIN có thể vừa được lưu: danh sách chứng thư hỏi lại kho ở lần vẽ tới
                        self.chung_thu.quen_pin_luu();
                        return;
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
                        // Nhật ký: lần ký mới thì mở nhật ký mới; ký tiếp lần trước thì nối vào nhật ký đã lưu; ký lại file
                        // lỗi / tiếp tục sau rút token thì ghi tiếp nhật ký đang có
                        if std::mem::take(&mut self.chay.nhat_ky_moi) {
                            self.chay.nhat_ky = self.chay.nguon_man.as_ref().map(|n| NhatKyLo::moi(n, &yc));
                            self.chay.tiep_lo = None;
                        } else {
                            if let Some(nk) = self.chay.tiep_lo.take() {
                                self.chay.nhat_ky = Some(nk);
                            }
                            if let Some(nk) = &mut self.chay.nhat_ky {
                                nk.them_lo(&yc);
                            }
                        }
                        self.chay.nhat_ky_doi = true;
                        self.chay.nhat_ky_luc = None;
                        self.chay.nhat_ky_giay_truoc = self.chay.nhat_ky.as_ref().map_or(0, |nk| nk.tong_giay);
                        self.chay.lo = Some(DangChay { nhan: lo.nhan, dk: lo.dieu_khien, tong: yc.files.len(), yc, ok: 0, loi: 0, vua_xong: String::new(), co_tsa: None, tam_dung: None, ket_thuc: None, bang: Vec::new(), hong: Vec::new(), dong_sau: false, loi_i: Vec::new(), ok_truoc, tong_goc, luot, bat_dau: Instant::now(), tam_tu: None, da_tam: Duration::ZERO });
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
                        if let Some(nk) = &mut self.chay.nhat_ky {
                            nk.danh_dau(nguon, TrangThaiNk::Xong);
                            self.chay.nhat_ky_doi = true;
                        }
                    }
                    lo.vua_xong = ten;
                    if let Some(m) = self.chay.map.get(i).and_then(|&k| self.ds.get_mut(k)) {
                        m.tt = TrangThaiFile::Xong;
                        m.chon = false;
                    }
                }
                SuKien::Loi { i, ten, chu, chua_ky, hong } => {
                    if !chua_ky {
                        lo.loi += 1;
                        // File hỏng không vào "Ký lại file lỗi": ký lại cũng không được
                        if hong {
                            lo.hong.extend(lo.yc.files.get(i).cloned());
                        } else {
                            lo.loi_i.push(i);
                        }
                        if let Some(m) = self.chay.map.get(i).and_then(|&k| self.ds.get_mut(k)) {
                            m.tt = TrangThaiFile::Loi(chu.clone());
                        }
                        if let (Some(nk), Some(f)) = (&mut self.chay.nhat_ky, lo.yc.files.get(i)) {
                            nk.danh_dau(f, TrangThaiNk::Loi { ly_do: chu.clone(), hong });
                            self.chay.nhat_ky_doi = true;
                        }
                    }
                    lo.bang.push(DongLoi { ten, ly_do: chu, chua_ky, hong });
                }
                SuKien::TamDung(ly_do) => {
                    lo.tam_dung = Some(ly_do);
                    lo.tam_tu.get_or_insert_with(Instant::now);
                }
                SuKien::TiepTuc => {
                    lo.tam_dung = None;
                    if let Some(t) = lo.tam_tu.take() {
                        lo.da_tam += t.elapsed();
                    }
                }
                SuKien::KetThuc(tk) => {
                    if tk.thu_muc_ra.is_some() {
                        self.chay.thu_muc_ra = tk.thu_muc_ra.clone();
                    }
                    if let Some(nk) = &mut self.chay.nhat_ky {
                        nk.ket_thuc = true;
                        self.chay.nhat_ky_doi = true;
                    }
                    lo.ket_thuc = Some(tk);
                    ket_thuc = true;
                    break;
                }
            }
        }
        self.ghi_nhat_ky();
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

    /// Ghi nhật ký lô xuống đĩa khi có thay đổi. Lô đã kết thúc mà không còn gì để ký tiếp thì xoá nhật ký.
    fn ghi_nhat_ky(&mut self) {
        // Tổng thời gian: các lượt trước + lượt này (ghi cả khi đang chạy, để tắt ngang vẫn giữ được)
        let luot_nay = self.chay.lo.as_ref().map(|l| l.thoi_gian().as_secs());
        let truoc = self.chay.nhat_ky_giay_truoc;
        if let (Some(nk), Some(g)) = (&mut self.chay.nhat_ky, luot_nay) {
            nk.tong_giay = truoc + g;
        }
        let Some(nk) = &self.chay.nhat_ky else { return };
        // Đang ký: ghi tối đa mỗi giây một lần; lô kết thúc thì ghi ngay
        let som = self.chay.nhat_ky_luc.is_some_and(|t| t.elapsed() < Duration::from_secs(1));
        if !self.chay.nhat_ky_doi || (som && !nk.ket_thuc) {
            return;
        }
        self.chay.nhat_ky_doi = false;
        self.chay.nhat_ky_luc = Some(Instant::now());
        if nk.ket_thuc && !nk.can_hoi() {
            NhatKyLo::xoa();
        } else {
            nk.ghi();
        }
    }

    /// Mọi hộp thoại của việc chạy: trùng tên, license, PIN, lỗi, tiến độ / kết quả, ký tiếp lần trước.
    pub(super) fn cac_hop(&mut self, ctx: &egui::Context, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        self.hop_tiep_lo(ctx);
        self.hop_thieu_cho(ctx);
        self.hop_trung_ten(ctx);
        self.hop_license_ky(ctx);
        self.hop_loi(ctx);
        self.hop_pin(ctx, cfg);
        self.hop_dang_mo(ctx);
        self.hop_tien_do(ctx, cfg, nguon);
    }

    /// Hộp "Lần ký trước chưa xong": đọc nhật ký lô một lần mỗi phiên app khi vào màn Ký số (và khi mở lại đúng nguồn
    /// đó từ Gần đây). Ký tiếp: mở lại nguồn, dọn file tạm còn sót, chọn sẵn các file còn lại.
    fn hop_tiep_lo(&mut self, ctx: &egui::Context) {
        if !self.chay.da_kiem_nhat_ky {
            self.chay.da_kiem_nhat_ky = true;
            if !self.dang_chay() {
                self.chay.hoi_tiep = NhatKyLo::doc().filter(NhatKyLo::can_hoi);
            }
        }
        let Some(nk) = &self.chay.hoi_tiep else { return };
        let (da, tong, con, hong) = (nk.so_da_ky(), nk.files.len(), nk.con_lai().count(), nk.file_hong().count());
        let mut chu = format!(
            "Lần ký lúc {} ở *{}* {}: đã ký {da}/{tong} file{}, còn {con} file chưa ký hoặc lỗi có thể ký lại.",
            nk.luc,
            nk.nguon.display(),
            if nk.ket_thuc { "còn file lỗi" } else { "bị dừng giữa chừng (app tắt, mất điện…)" },
            if nk.tong_giay > 0 { format!(" trong {}", tg(nk.tong_giay)) } else { String::new() }
        );
        if hong > 0 {
            chu += &format!(" {hong} file PDF hỏng không đưa vào lần ký tiếp, cần kiểm tra lại.");
        }
        chu += " *Ký tiếp* chỉ chọn các file còn lại, giữ vị trí dấu như lần trước và không tính thêm lượt.";
        let mut chon: Option<u8> = None;
        kieu::hop_nho(ctx, "ks_tiep_lo", 460.0, "Lần ký trước chưa xong", |ui| {
            kh::than_chu(ui, &chu);
            kieu::chan_hop(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kieu::nut(ui, None, &format!("Ký tiếp {con} file"), KieuNut::Chinh, true).clicked() {
                        chon = Some(0);
                    }
                    if kieu::nut(ui, None, "Để sau", KieuNut::Thuong, true).on_hover_text("Đóng hộp này; mở lại thư mục đó từ Gần đây hoặc lần mở app sau sẽ hỏi lại").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        chon = Some(1);
                    }
                    if kieu::nut(ui, None, "Bỏ lần ký này", KieuNut::Thuong, true).on_hover_text("Không ký tiếp và không hỏi lại").clicked() {
                        chon = Some(2);
                    }
                });
            });
        });
        match chon {
            Some(0) => {
                let Some(nk) = self.chay.hoi_tiep.take() else { return };
                nk.don_tep_tam();
                if !nk.nguon.exists() {
                    NhatKyLo::xoa();
                    self.bao(format!("Không còn thấy {}", nk.nguon.display()));
                    return;
                }
                let dang_mo_dung = self.mot_file.as_ref().or(self.goc.as_ref()) == Some(&nk.nguon) && self.nhan_ds.is_none() && !self.ds.is_empty();
                if !dang_mo_dung && !self.mo_duong_dan(nk.nguon.clone()) {
                    self.bao(format!("Không mở được {}", nk.nguon.display()));
                    return;
                }
                self.chay.hoi_tiep = None;
                self.chay.tiep_lo = Some(nk);
                self.chay.da_ap_tiep = false;
                if dang_mo_dung {
                    self.ap_tiep_lo();
                }
            }
            Some(1) => self.chay.hoi_tiep = None,
            Some(_) => {
                NhatKyLo::xoa();
                self.chay.hoi_tiep = None;
            }
            None => {}
        }
    }

    /// Danh sách file của nguồn đã nạp: chọn đúng các file còn lại của lần ký trước, đánh dấu file đã ký / hỏng.
    pub(super) fn ap_tiep_lo(&mut self) {
        if self.chay.da_ap_tiep {
            return;
        }
        let Some(nk) = &mut self.chay.tiep_lo else { return };
        if self.mot_file.as_ref().or(self.goc.as_ref()) != Some(&nk.nguon) {
            return;
        }
        self.chay.da_ap_tiep = true;
        let mut n = 0;
        for m in &mut self.ds {
            let Some(muc) = nk.muc(&m.f.duong_dan) else {
                m.chon = false;
                continue;
            };
            match &muc.tt {
                TrangThaiNk::Xong => (m.chon, m.tt) = (false, TrangThaiFile::Xong),
                TrangThaiNk::Loi { ly_do, hong: true } => (m.chon, m.tt) = (false, TrangThaiFile::Loi(ly_do.clone())),
                TrangThaiNk::Loi { ly_do, hong: false } => {
                    (m.chon, m.tt) = (true, TrangThaiFile::Loi(ly_do.clone()));
                    n += 1;
                }
                TrangThaiNk::Chua => {
                    m.chon = true;
                    n += 1;
                }
            }
        }
        self.bao(format!("Đã chọn {n} file còn lại của lần ký trước: bấm Ký số để ký tiếp"));
    }

    /// Mở lại đúng nguồn của lần ký trước chưa xong (từ Gần đây): hỏi lại có ký tiếp không.
    pub(super) fn hoi_tiep_neu_dung_nguon(&mut self) {
        let dang = self.mot_file.as_ref().or(self.goc.as_ref());
        if self.chay.tiep_lo.is_none() && self.chay.hoi_tiep.is_none() {
            self.chay.hoi_tiep = NhatKyLo::doc().filter(|nk| nk.can_hoi() && Some(&nk.nguon) == dang);
        }
    }

    fn hop_thieu_cho(&mut self, ctx: &egui::Context) {
        let Some(ds) = &self.chay.thieu_cho else { return };
        let thieu = ds.iter().any(ThieuCho::thieu);
        let mut chu = String::new();
        for t in ds {
            chu += &format!(
                "Ổ chứa *{}* còn trống {}, lô này cần khoảng {}",
                t.thu_muc.display(),
                dung_luong::de_doc(t.trong),
                dung_luong::de_doc(t.can)
            );
            chu += &if t.thieu() {
                format!(": chỉ đủ chỗ cho khoảng {} / {} file.\n", t.du_cho, t.tong_file)
            } else {
                " (gần hết chỗ).\n".to_owned()
            };
        }
        chu += "Giải phóng chỗ trống hoặc đổi thư mục lưu kết quả trong Cấu hình. *Vẫn ký* thì lô tự tạm dừng khi ổ đầy, dọn chỗ xong bấm Tiếp tục.";
        let mut chon: Option<bool> = None;
        // Cùng kiểu hộp cảnh báo của màn (dải tiêu đề tô màu + icon): thiếu chỗ thì đỏ, sát nút thì vàng
        let (nen, mau, tieu_de) = if thieu { (kieu::DO_NEN, kieu::DO_DAM, "Không đủ dung lượng ổ đĩa") } else { (kieu::VANG_NEN, kieu::CAM_CHU, "Ổ đĩa sắp đầy") };
        let kq = kieu::hop_ks(ctx, "ks_thieu_cho", 480.0, "canh_bao", tieu_de, nen, mau, |ui| {
            kh::than_chu(ui, &chu);
            kieu::chan_hop(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kieu::nut(ui, None, "Vẫn ký", if thieu { KieuNut::Thuong } else { KieuNut::Chinh }, true).clicked() {
                        chon = Some(true);
                    }
                    if kieu::nut(ui, None, "Huỷ", if thieu { KieuNut::Chinh } else { KieuNut::Thuong }, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        chon = Some(false);
                    }
                });
            });
        });
        if kq.should_close() {
            chon = chon.or(Some(false));
        }
        let Some(ky) = chon else { return };
        self.chay.thieu_cho = None;
        match (ky, self.chay.yc_cho.take()) {
            (true, Some(yc)) => self.sau_kiem_cho(yc),
            _ => self.chay.map.clear(),
        }
    }

    fn hop_trung_ten(&mut self, ctx: &egui::Context) {
        let Some(ke) = &self.chay.trung else { return };
        let so_trung = ke.iter().filter(|k| k.da_co).count();
        let mut chon: Option<Option<XuLyTrung>> = None;
        kieu::hop_nho(ctx, "ks_trung_ten", 440.0, "File kết quả đã có", |ui| {
            kh::than_chu(ui, &format!("Đã có {so_trung} file kết quả trùng tên trong thư mục ra. *Giữ cả hai* thêm (1), (2)… vào tên file mới; *Ghi đè* thay bản đã ký trước (không bao giờ đụng file gốc)."));
            kieu::chan_hop(ui, |ui| {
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
        kieu::hop_nho(ctx, "ks_loi", 440.0, "Không ký được", |ui| {
            kh::than_chu(ui, loi);
            kieu::chan_hop(ui, |ui| {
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
        let (tieu_de, loi_nhan) = if mo.chi_ket_noi() {
            ("Đang kết nối token", "Đang mở khoá token. Nếu token hiện hộp nhập mã PIN riêng, hãy nhập ở đó.")
        } else {
            ("Đang chuẩn bị ký", "Đang mở khoá token và ký thử. Nếu token hiện hộp nhập mã PIN riêng, hãy nhập ở đó.")
        };
        kieu::hop_nho(ctx, "ks_dang_mo", 380.0, tieu_de, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.add(egui::Label::new(RichText::new(loi_nhan).font(font(13.5, false)).color(kieu::chu())).wrap());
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
            (None, Some(LyDoTamDung::DayO)) => ("Ổ ĐĨA ĐẦY", kieu::DO_DAM, kieu::CAM),
            (None, Some(LyDoTamDung::NguoiDung)) => ("ĐANG TẠM DỪNG", kieu::CHU_PHU, kieu::CHU_MO),
            (None, None) if lo.luot > 1 => ("ĐANG KÝ LẠI FILE LỖI", kieu::XANH_CHU, kieu::nhan()),
            (None, None) => ("ĐANG KÝ SỐ", kieu::XANH_CHU, kieu::nhan()),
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
        let mm_ss = tg;
        let da_chay = lo.chay_thuc().as_secs();
        // Tổng cả lần ký (các lượt ký lại / ký tiếp trước đó + lượt này), theo nhật ký lô
        let tong_ca_lan = self.chay.nhat_ky.as_ref().map_or(0, |_| self.chay.nhat_ky_giay_truoc) + lo.thoi_gian().as_secs();
        let dong_phu = match &lo.ket_thuc {
            Some(t) => {
                let tsa = match lo.co_tsa {
                    Some(true) => " · có dấu thời gian",
                    Some(false) => " · không có dấu thời gian",
                    None => "",
                };
                let luot_nay = t.thoi_gian.as_secs().max(1);
                let tong = if tong_ca_lan > luot_nay { format!(" · tổng cả lần ký {}", mm_ss(tong_ca_lan)) } else { String::new() };
                format!("Hết {}{tong}{tsa}", mm_ss(luot_nay))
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
        let cd = kieu::co_dien();
        // Dòng trạng thái: Red Hat chữ hoa nhỏ ở đầu thân; Cổ điển chữ thường, đậm, nằm trong dải tiêu đề xám nhạt
        let mau_tt = if cd && mau_tt == kieu::XANH_CHU { kieu::CD_XANH } else { mau_tt };
        let trang_thai = if cd { chu_thuong_dau(trang_thai) } else { trang_thai.to_owned() };
        let dong_trang_thai = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&trang_thai).font(if cd { font(13.0, true) } else { font(11.5, false) }).color(mau_tt));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if loi_chung.is_none() {
                        ui.label(RichText::new(format!("{:.0}%", phan(da) * 100.0)).font(font(if cd { 13.5 } else { 15.0 }, false)).color(kieu::chu()));
                    }
                });
            });
        };
        egui::Modal::new(egui::Id::NULL.with("ks_tien_do")).frame(kieu::khung_hop()).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
            kieu::ap_kieu(ui);
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if cd {
                egui::Frame::new().fill(kieu::CD_NEN_DAI).corner_radius(egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }).inner_margin(egui::Margin { left: 12, right: 12, top: 9, bottom: 9 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    dong_trang_thai(ui);
                });
                kh::ke_ngang(ui, kieu::CD_VIEN);
            }
            egui::Frame::new().inner_margin(if cd { egui::Margin { left: 12, right: 12, top: 12, bottom: 12 } } else { egui::Margin { left: 20, right: 20, top: 18, bottom: 14 } }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                if !cd {
                    dong_trang_thai(ui);
                }
                if loi_chung.is_none() {
                    ui.add(egui::Label::new(RichText::new(&dong_chinh).font(font(16.0, false)).color(kieu::chu())).truncate()).on_hover_text(&dong_chinh);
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
                if lo.tam_dung == Some(LyDoTamDung::DayO) && lo.ket_thuc.is_none() {
                    kieu::hop_bao(ui, "canh_bao", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Ổ đĩa lưu kết quả đã đầy. ", true), (&format!("{ok} file đã ký giữ nguyên; file đang ký không bị ghi dở."), false)], kieu::DO_DAM));
                    ui.add(egui::Label::new(RichText::new(format!("Xoá bớt file hoặc giải phóng chỗ trống trên ổ đĩa rồi bấm Tiếp tục để ký {con_lai} file còn lại.")).font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
                }
                if !lo.bang.is_empty() {
                    khung_file_loi(ui, &lo.bang);
                }
                if xong && !lo.hong.is_empty() {
                    let n = lo.hong.len();
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(format!("{n} file PDF hỏng (mã hoá, bị khoá ký thêm hoặc cấu trúc lỗi): ký lại cũng không được, hãy kiểm tra hoặc thay các file này.")).font(font(12.0, false)).color(kieu::DO_DAM)).wrap());
                    });
                    if kieu::nut(ui, None, "Chép danh sách file hỏng", KieuNut::Thuong, true).on_hover_text("Chép đường dẫn đầy đủ của các file hỏng, mỗi file một dòng").clicked() {
                        viec = ViecTienDo::ChepHong;
                    }
                }
            });
            kh::ke_ngang(ui, kieu::vien_nhat());
            egui::Frame::new().fill(if cd { kieu::CD_NEN_DAI } else { Color32::TRANSPARENT }).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: kieu::goc(16, 4), se: kieu::goc(16, 4) }).inner_margin(if cd { egui::Margin::symmetric(12, 8) } else { egui::Margin::symmetric(16, 10) }).show(ui, |ui| {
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
                        (None, Some(LyDoTamDung::NguoiDung | LyDoTamDung::DayO)) => {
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
        if viec == ViecTienDo::ChepHong {
            if let Some(l) = &self.chay.lo {
                ctx.copy_text(l.hong.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"));
            }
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
            ViecTienDo::ChepHong => {
                let n = self.chay.lo.as_ref().map_or(0, |l| l.hong.len());
                self.bao(format!("Đã chép {n} đường dẫn file hỏng"));
            }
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

/// Chữ hoa chuyển thành chữ thường, chỉ chữ cái đầu viết hoa ("ĐANG KÝ SỐ" thành "Đang ký số").
pub(super) fn chu_thuong_dau(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|d| d.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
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
    ChepHong,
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
            let mau_chu = if do_chu { kieu::DO_DAM } else { kieu::chu() };
            ui.label(RichText::new(so.to_string()).font(font(12.5, false)).color(mau_chu));
            ui.label(RichText::new(nhan).font(font(12.5, false)).color(if do_chu { kieu::DO_DAM } else { kieu::CHU_VUA }));
            ui.add_space(9.0);
        };
        muc(ui, kieu::XANH_LA, ok, "đã ký", false);
        muc(ui, kieu::vien_o(), con, "chưa ký", false);
        muc(ui, kieu::DO, loi, "lỗi", loi > 0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(nguoi_ky).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate()).on_hover_text("Chứng thư đang dùng để ký");
        });
    });
}

/// Khung đỏ nhạt chỉ nêu các file lỗi / chưa ký: chấm · tên · lý do (rê chuột xem đủ lý do).
fn khung_file_loi(ui: &mut egui::Ui, bang: &[DongLoi]) {
    egui::Frame::new().fill(Color32::from_rgb(0xFD, 0xF1, 0xF0)).stroke(Stroke::new(1.0, Color32::from_rgb(0xF3, 0xC6, 0xC1))).corner_radius(kieu::goc(10, 3)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(96.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(7.0, 4.0);
            for DongLoi { ten, ly_do: chu, chua_ky, hong } in bang {
                ui.horizontal(|ui| {
                    let (o, _) = ui.allocate_exact_size(egui::vec2(6.0, crate::giao_dien::chu_de::khung(14.0)), Sense::hover());
                    ui.painter().circle_filled(o.center(), 3.0, if *chua_ky { kieu::CAM } else { kieu::DO });
                    let rong_ten = (ui.available_width() * 0.45).max(60.0);
                    let g = crate::app::trang_chu::cat(ui.painter(), ten, font(12.5, false), kieu::chu(), rong_ten, false);
                    let (o_ten, ph) = ui.allocate_exact_size(g.size(), Sense::hover());
                    ui.painter().galley(o_ten.min, g, Color32::PLACEHOLDER);
                    ph.on_hover_text(ten);
                    let chu = if *hong { format!("File hỏng · {chu}") } else { chu.clone() };
                    ui.add(egui::Label::new(RichText::new(&chu).font(font(12.5, false)).color(kieu::DO_DAM)).truncate()).on_hover_text(&chu);
                });
            }
        });
    });
}

#[cfg(test)]
mod tests_tg {
    use super::tg;

    #[test]
    fn thoi_luong_duoi_mot_gio_la_phut_giay_tu_mot_gio_co_gio() {
        assert_eq!(tg(425), "07:05");
        assert_eq!(tg(74_096), "20:34:56");
        assert_eq!(tg(3600), "1:00:00");
    }
}
