//! Máy trạng thái TWAIN (trạng thái 1 → 7 → 1) viết trên `trait Dsm`, nên chạy và test được trên mọi hệ điều hành
//! bằng DSM giả. Chỉ `dsm_windows.rs` nối với `TWAINDSM.dll` thật.
//!
//! Trạng thái theo đặc tả: 1 chưa nạp DSM, 3 DSM mở, 4 DS mở, 5 DS bật, 6 sẵn sàng truyền, 7 đang truyền.
//! Truyền ảnh bằng `DAT_IMAGEFILEXFER` định dạng JFIF (driver nén JPEG), từng trang ra file.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::ffi::*;
<<<<<<< HEAD:dema4_rs/src/chuc_nang/scan_canon/core/twain/may_trang_thai.rs
use crate::chuc_nang::scan_canon::core::may_quet::{doc_kich_thuoc_jpeg, ten_tep_trang, CauHinhQuet, LoiQuet, Mat, MatTrang, Mau, SuKienQuet, ThietBi};
=======
use crate::chuc_nang::scan_canon::core::may_quet::{doc_kich_thuoc_jpeg, ten_tep_trang, CauHinhQuet, KhoGiay, LoiQuet, Mat, MatTrang, Mau, SuKienQuet, ThietBi};
>>>>>>> feat/scan-canon:dema4_rs/src/chuc_nang/scan_canon/loi/twain/may_trang_thai.rs

/// Chờ `MSG_XFERREADY` sau khi bật DS: quá chừng này mà DS im thì coi là treo.
pub const HAN_CHO_XFERREADY: Duration = Duration::from_secs(30);
/// Lát chờ sự kiện giữa hai lần kiểm tra cờ dừng.
const LAT_CHO: Duration = Duration::from_millis(100);
/// Số máy tối đa khi liệt kê (chặn vòng lặp vô hạn nếu DSM trả sai).
const TOI_DA_MAY: usize = 64;

/// Giá trị một CAP (kiểu phần tử TWAIN quyết định cách mã hoá trong vật chứa).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GiaTri {
    Bool(bool),
    U16(u16),
    I16(i16),
    Fix32(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cap {
    pub ma: u16,
    pub gia_tri: GiaTri,
}

/// Một nguồn dữ liệu (driver máy quét) do DSM liệt kê; `ten` = `ProductName`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DinhDanhDs {
    pub ten: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThongTinAnh {
    pub rong: u32,
    pub cao: u32,
    pub dpi: u32,
}

/// Dữ liệu kèm theo bộ ba (DG, DAT, MSG), đã gõ kiểu; lớp thật đổi sang cấu trúc `ffi`.
pub enum DuLieu<'a> {
    Khong,
    DinhDanh(&'a mut DinhDanhDs),
    Cap(&'a mut Cap),
    /// `DAT_USERINTERFACE`: hiện hộp thoại của driver hay không.
    GiaoDien { hien: bool },
    /// `DAT_SETUPFILEXFER`: file đích và định dạng.
    TepXfer { duong_dan: &'a Path, dinh_dang: u16 },
    /// `DAT_PENDINGXFERS`: số ảnh còn chờ (đầu ra).
    Cho(&'a mut u16),
    ThongTinAnh(&'a mut ThongTinAnh),
}

/// Sự kiện từ DS (qua vòng thông điệp).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuKienDs {
    XferReady,
    CloseDsReq,
    DeviceEvent,
}

/// Một lời gọi `DSM_Entry` ở mức bộ ba. Trả (TWRC, TWCC nếu thất bại).
pub trait Dsm {
    fn goi(&mut self, dg: u32, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16, Option<u16>);
    /// Bơm thông điệp tới khi DS báo sự kiện hoặc hết `het_han`.
    fn cho_su_kien(&mut self, het_han: Duration) -> Option<SuKienDs>;
}

impl<T: Dsm + ?Sized> Dsm for &mut T {
    fn goi(&mut self, dg: u32, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16, Option<u16>) {
        (**self).goi(dg, dat, msg, du_lieu)
    }
    fn cho_su_kien(&mut self, het_han: Duration) -> Option<SuKienDs> {
        (**self).cho_su_kien(het_han)
    }
}

/// CAP đã đặt được và CAP bị bỏ qua (kèm TWCC), để ghi log / hiển thị chẩn đoán.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaoCaoCap {
    pub da_dat: Vec<u16>,
    pub bo_qua: Vec<(u16, u16)>,
}

/// Lỗi của DS (TWRC / TWCC) → lỗi người dùng đọc được.
pub fn loi_tu_ma(rc: u16, cc: Option<u16>) -> LoiQuet {
    match cc {
        Some(TWCC_PAPERDOUBLEFEED) => LoiQuet::NapChong,
        Some(TWCC_PAPERJAM) => LoiQuet::KetGiay,
        Some(TWCC_NOMEDIA) => LoiQuet::HetGiay,
        Some(TWCC_CHECKDEVICEONLINE) => LoiQuet::MatKetNoi,
        Some(TWCC_NODS) => LoiQuet::KhongThayMay,
        Some(TWCC_FILEWRITEERROR) => LoiQuet::Khac("Driver không ghi được file ảnh (đĩa đầy hoặc đường dẫn không hợp lệ).".into()),
        _ => LoiQuet::Khac(format!("Lỗi từ driver máy quét (TWRC {rc}, TWCC {}).", cc.map_or_else(|| "-".to_string(), |c| c.to_string()))),
    }
}

/// Driver chỉ nhận tên file ANSI: đường dẫn có ký tự ngoài ASCII (tên Việt) thì ghi tạm vào `thu_muc_tam`
/// rồi đổi chỗ. Trả (file driver ghi, file đích cuối).
pub fn duong_dan_ghi(thu_muc_lo: &Path, so: u32, thu_muc_tam: &Path) -> (PathBuf, PathBuf) {
    let ten = ten_tep_trang(so);
    let dich = thu_muc_lo.join(&ten);
    let co_so = if thu_muc_lo.to_str().is_some_and(|s| s.is_ascii()) { thu_muc_lo } else { thu_muc_tam };
    (co_so.join(format!("{ten}.tmp")), dich)
}

/// Đổi tên, nếu khác ổ đĩa thì sao chép rồi xoá.
fn di_chuyen(tu: &Path, den: &Path) -> std::io::Result<()> {
    if tu == den {
        return Ok(());
    }
    if std::fs::rename(tu, den).is_ok() {
        return Ok(());
    }
    std::fs::copy(tu, den)?;
    std::fs::remove_file(tu)
}

pub struct PhienTwain<D: Dsm> {
    dsm: D,
    trang_thai: u8,
    han_xfer: Duration,
    thu_muc_tam: PathBuf,
}

impl<D: Dsm> PhienTwain<D> {
    pub fn moi(dsm: D, thu_muc_tam: PathBuf) -> Self {
        Self { dsm, trang_thai: 1, han_xfer: HAN_CHO_XFERREADY, thu_muc_tam }
    }

    pub fn voi_han_xfer(mut self, han: Duration) -> Self {
        self.han_xfer = han;
        self
    }

    pub fn trang_thai(&self) -> u8 {
        self.trang_thai
    }

    /// Lấy DSM ra (test dùng để xem nhật ký lời gọi).
    pub fn dsm(&self) -> &D {
        &self.dsm
    }

    fn dieu_khien(&mut self, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16, Option<u16>) {
        self.dsm.goi(DG_CONTROL, dat, msg, du_lieu)
    }

    /// 1 → 3.
    pub fn mo_dsm(&mut self) -> Result<(), LoiQuet> {
        let (rc, cc) = self.dieu_khien(DAT_PARENT, MSG_OPENDSM, DuLieu::Khong);
        if rc != TWRC_SUCCESS {
            return Err(match cc {
                Some(_) => loi_tu_ma(rc, cc),
                None => LoiQuet::KhongCoDsm,
            });
        }
        self.trang_thai = 3;
        Ok(())
    }

    /// Liệt kê các DS đang có (cần trạng thái 3).
    pub fn liet_ke(&mut self) -> Result<Vec<ThietBi>, LoiQuet> {
        let mut ds = Vec::new();
        let mut msg = MSG_GETFIRST;
        while ds.len() < TOI_DA_MAY {
            let mut d = DinhDanhDs::default();
            let (rc, _) = self.dieu_khien(DAT_IDENTITY, msg, DuLieu::DinhDanh(&mut d));
            // ENDOFLIST, hoặc thất bại ở GETFIRST khi không có máy nào
            if rc != TWRC_SUCCESS {
                break;
            }
            ds.push(ThietBi { ma: d.ten.clone(), ten: d.ten });
            msg = MSG_GETNEXT;
        }
        Ok(ds)
    }

    /// 3 → 4.
    pub fn mo_ds(&mut self, tb: &ThietBi) -> Result<(), LoiQuet> {
        let mut d = DinhDanhDs { ten: tb.ma.clone() };
        let (rc, cc) = self.dieu_khien(DAT_IDENTITY, MSG_OPENDS, DuLieu::DinhDanh(&mut d));
        if rc != TWRC_SUCCESS {
            return Err(loi_tu_ma(rc, cc.or(Some(TWCC_NODS))));
        }
        self.trang_thai = 4;
        Ok(())
    }

    fn dat_mot_cap(&mut self, ma: u16, gia_tri: GiaTri) -> (u16, Option<u16>) {
        let mut cap = Cap { ma, gia_tri };
        self.dieu_khien(DAT_CAPABILITY, MSG_SET, DuLieu::Cap(&mut cap))
    }

    /// Đặt CAP theo hồ sơ (cần trạng thái 4). CAP tuỳ chọn mà DS không hỗ trợ thì bỏ qua và ghi vào báo cáo.
    /// Nếu thiếu khay nạp, truyền file hoặc JFIF thì lỗi, vì không có đường quét thay thế.
    pub fn dat_cap(&mut self, ch: &CauHinhQuet) -> Result<BaoCaoCap, LoiQuet> {
        let hai_mat = ch.mat == Mat::HaiMat;
        // Tự phát hiện khổ chỉ khi khổ giấy là tự động; khổ cố định thì tắt để driver không cắt theo mép
        let auto = ch.tu_kho && ch.kho_giay == KhoGiay::TuDong;
        // (CAP, giá trị, bắt buộc). Khay nạp đặt trước hai mặt / tự quét; cơ chế truyền đặt trước khi bật DS.
        let danh_sach = [
            (CAP_FEEDERENABLED, GiaTri::Bool(true), Some("Máy quét không có khay nạp giấy tự động.")),
            (CAP_DUPLEXENABLED, GiaTri::Bool(hai_mat), None),
            (CAP_AUTOSCAN, GiaTri::Bool(true), None),
            (CAP_XFERCOUNT, GiaTri::I16(-1), None),
            (CAP_INDICATORS, GiaTri::Bool(false), None),
            (ICAP_XFERMECH, GiaTri::U16(TWSX_FILE), Some("Driver không hỗ trợ truyền ảnh qua file.")),
            (ICAP_UNITS, GiaTri::U16(TWUN_INCHES), None),
            // Khổ giấy: A4 / A3 đặt cố định; tự động thì bỏ cố định và để driver phát hiện theo mép giấy / kích thước tờ
            (ICAP_SUPPORTEDSIZES, GiaTri::U16(match ch.kho_giay { KhoGiay::TuDong => TWSS_NONE, KhoGiay::A4 => TWSS_A4, KhoGiay::A3 => TWSS_A3 }), None),
            (ICAP_PIXELTYPE, GiaTri::U16(if ch.mau == Mau::Mau { TWPT_RGB } else { TWPT_GRAY }), None),
            (ICAP_XRESOLUTION, GiaTri::Fix32(ch.dpi as f32), None),
            (ICAP_YRESOLUTION, GiaTri::Fix32(ch.dpi as f32), None),
            (ICAP_IMAGEFILEFORMAT, GiaTri::U16(TWFF_JFIF), Some("Driver không hỗ trợ truyền ảnh JPEG (JFIF).")),
            (ICAP_COMPRESSION, GiaTri::U16(TWCP_JPEG), None),
            (ICAP_JPEGQUALITY, GiaTri::I16(i16::from(ch.jpeg_q.clamp(1, 100))), None),
            // Luôn để app tự dò trang trắng (người dùng duyệt), không để driver bỏ ngầm
            (ICAP_AUTODISCARDBLANKPAGES, GiaTri::I16(TWBP_DISABLE), None),
            (ICAP_AUTOMATICDESKEW, GiaTri::Bool(ch.nghieng), None),
            (ICAP_AUTOMATICBORDERDETECTION, GiaTri::Bool(auto), None),
            (ICAP_AUTOSIZE, GiaTri::U16(if auto { TWAS_AUTO } else { TWAS_NONE }), None),
        ];
        let mut bao_cao = BaoCaoCap::default();
        for (ma, gia_tri, bat_buoc) in danh_sach {
            let (rc, cc) = self.dat_mot_cap(ma, gia_tri);
            // CHECKSTATUS: DS đã chỉnh giá trị gần nhất, vẫn dùng được
            if rc == TWRC_SUCCESS || rc == TWRC_CHECKSTATUS {
                bao_cao.da_dat.push(ma);
            } else if let Some(chu) = bat_buoc {
                return Err(LoiQuet::Khac(chu.into()));
            } else {
                bao_cao.bo_qua.push((ma, cc.unwrap_or(0)));
            }
        }
        if ch.trung_nap {
            for (ma, gia_tri) in [(CAP_DOUBLEFEEDDETECTION, GiaTri::U16(TWDF_ULTRASONIC)), (CAP_DOUBLEFEEDDETECTIONRESPONSE, GiaTri::U16(TWDP_STOP))] {
                let (rc, cc) = self.dat_mot_cap(ma, gia_tri);
                if rc == TWRC_SUCCESS || rc == TWRC_CHECKSTATUS {
                    bao_cao.da_dat.push(ma);
                } else {
                    bao_cao.bo_qua.push((ma, cc.unwrap_or(0)));
                }
            }
        }
        Ok(bao_cao)
    }

    /// Còn giấy trong khay không (`CAP_FEEDERLOADED`); DS không trả lời được thì coi là còn.
    fn khay_co_giay(&mut self) -> bool {
        let mut cap = Cap { ma: CAP_FEEDERLOADED, gia_tri: GiaTri::Bool(true) };
        let (rc, _) = self.dieu_khien(DAT_CAPABILITY, MSG_GETCURRENT, DuLieu::Cap(&mut cap));
        rc != TWRC_SUCCESS || cap.gia_tri != GiaTri::Bool(false)
    }

    /// Bật DS, nhận từng trang và ghi `p%06d.jpg` vào `ra` (đánh số từ `so_dau`). Mỗi trang xong là một `Trang`
    /// qua `phat`, chỉ sau khi file đã ở đúng chỗ. Trả số trang đã nhận. Người dùng bấm dừng (`dung`) thì ngừng nạp
    /// sau trang đang chạy, không mất trang đã nhận. Kết thúc (kể cả lỗi) cần gọi `dong`.
    pub fn quet(&mut self, ch: &CauHinhQuet, ra: &Path, so_dau: u32, dung: &AtomicBool, phat: &mut dyn FnMut(SuKienQuet)) -> Result<u32, LoiQuet> {
        if dung.load(Ordering::SeqCst) {
            return Ok(0);
        }
        if !self.khay_co_giay() {
            return Err(LoiQuet::HetGiay);
        }
        let (rc, cc) = self.dieu_khien(DAT_USERINTERFACE, MSG_ENABLEDS, DuLieu::GiaoDien { hien: false });
        if rc != TWRC_SUCCESS && rc != TWRC_CHECKSTATUS {
            return Err(loi_tu_ma(rc, cc));
        }
        self.trang_thai = 5;
        let han_het = Instant::now() + self.han_xfer;
        loop {
            if dung.load(Ordering::SeqCst) {
                return Ok(0);
            }
            let con_lai = han_het.saturating_duration_since(Instant::now());
            if con_lai.is_zero() {
                return Err(LoiQuet::Treo);
            }
            match self.dsm.cho_su_kien(con_lai.min(LAT_CHO)) {
                Some(SuKienDs::XferReady) => {
                    self.trang_thai = 6;
                    return self.truyen(ch, ra, so_dau, dung, phat);
                }
                // DS tự đóng (người dùng bấm Hủy trên máy)
                Some(SuKienDs::CloseDsReq) => return Ok(0),
                Some(SuKienDs::DeviceEvent) | None => {}
            }
        }
    }

    /// Vòng truyền ở trạng thái 6: SETUPFILEXFER → IMAGEFILEXFER → IMAGEINFO → ENDXFER.
    fn truyen(&mut self, ch: &CauHinhQuet, ra: &Path, so_dau: u32, dung: &AtomicBool, phat: &mut dyn FnMut(SuKienQuet)) -> Result<u32, LoiQuet> {
        let (mut so, mut dem, mut da_dung_khay) = (so_dau, 0u32, false);
        loop {
            // Bấm dừng: ngừng nạp thêm tờ. Ảnh đã quét sẵn trong máy vẫn được nhận (STOPFEEDER giữ lại, RESET bỏ)
            if dung.load(Ordering::SeqCst) && !da_dung_khay {
                da_dung_khay = true;
                let mut con = 0u16;
                let (rc, _) = self.dieu_khien(DAT_PENDINGXFERS, MSG_STOPFEEDER, DuLieu::Cho(&mut con));
                if rc != TWRC_SUCCESS {
                    self.dieu_khien(DAT_PENDINGXFERS, MSG_RESET, DuLieu::Cho(&mut con));
                    self.trang_thai = 5;
                    return Ok(dem);
                }
            }
            let (ghi, dich) = duong_dan_ghi(ra, so, &self.thu_muc_tam);
            // Lỗi tạo thư mục sẽ lộ ra ở bước driver ghi file hoặc đổi chỗ
            for cha in [ghi.parent(), Some(ra)].into_iter().flatten() {
                let _ = std::fs::create_dir_all(cha);
            }
            let (rc, cc) = self.dieu_khien(DAT_SETUPFILEXFER, MSG_SET, DuLieu::TepXfer { duong_dan: &ghi, dinh_dang: TWFF_JFIF });
            if rc != TWRC_SUCCESS {
                return Err(loi_tu_ma(rc, cc));
            }
            let (rc, cc) = self.dsm.goi(DG_IMAGE, DAT_IMAGEFILEXFER, MSG_GET, DuLieu::Khong);
            match rc {
                TWRC_XFERDONE | TWRC_SUCCESS => self.trang_thai = 7,
                // DS báo hủy (người dùng hủy trên máy)
                TWRC_CANCEL => {
                    let _ = std::fs::remove_file(&ghi);
                    return Ok(dem);
                }
                _ => {
                    let _ = std::fs::remove_file(&ghi);
                    return Err(loi_tu_ma(rc, cc));
                }
            }
            let mut tt = ThongTinAnh::default();
            let co_tt = self.dsm.goi(DG_IMAGE, DAT_IMAGEINFO, MSG_GET, DuLieu::ThongTinAnh(&mut tt)).0 == TWRC_SUCCESS;
            di_chuyen(&ghi, &dich).map_err(|e| LoiQuet::Khac(format!("Không ghi được ảnh trang: {e}")))?;
            let (rong, cao) = match (co_tt, tt) {
                (true, ThongTinAnh { rong, cao, .. }) if rong > 0 && cao > 0 => (rong, cao),
                _ => doc_kich_thuoc_jpeg(&dich).unwrap_or((0, 0)),
            };
            let dpi = if co_tt && tt.dpi > 0 { tt.dpi } else { ch.dpi };
            let mat = if ch.mat == Mat::HaiMat && dem % 2 == 1 { MatTrang::Sau } else { MatTrang::Truoc };
            phat(SuKienQuet::Trang { duong_dan: dich, mat, dpi, rong, cao });
            dem += 1;
            let mut con = 0u16;
            let (rc, cc) = self.dieu_khien(DAT_PENDINGXFERS, MSG_ENDXFER, DuLieu::Cho(&mut con));
            if rc != TWRC_SUCCESS {
                return Err(loi_tu_ma(rc, cc));
            }
            if con == 0 {
                self.trang_thai = 5;
                return Ok(dem);
            }
            self.trang_thai = 6;
            so += 1;
        }
    }

    /// Về trạng thái 1 từ bất kỳ trạng thái nào, bỏ qua lỗi từng bước. An toàn khi gọi nhiều lần.
    pub fn dong(&mut self) {
        let mut con = 0u16;
        if self.trang_thai == 7 {
            self.dieu_khien(DAT_PENDINGXFERS, MSG_ENDXFER, DuLieu::Cho(&mut con));
            self.trang_thai = 6;
        }
        if self.trang_thai == 6 {
            self.dieu_khien(DAT_PENDINGXFERS, MSG_RESET, DuLieu::Cho(&mut con));
            self.trang_thai = 5;
        }
        if self.trang_thai == 5 {
            self.dieu_khien(DAT_USERINTERFACE, MSG_DISABLEDS, DuLieu::GiaoDien { hien: false });
            self.trang_thai = 4;
        }
        if self.trang_thai == 4 {
            let mut d = DinhDanhDs::default();
            self.dieu_khien(DAT_IDENTITY, MSG_CLOSEDS, DuLieu::DinhDanh(&mut d));
            self.trang_thai = 3;
        }
        if self.trang_thai == 3 {
            self.dieu_khien(DAT_PARENT, MSG_CLOSEDSM, DuLieu::Khong);
            self.trang_thai = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::twain::dsm_gia::DsmGia;
    use std::sync::Arc;

    fn ch() -> CauHinhQuet {
        CauHinhQuet { dpi: 300, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() }
    }

    fn thu_muc_thu(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_mtt_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn tb() -> ThietBi {
        ThietBi { ma: "DR-G1130".into(), ten: "DR-G1130".into() }
    }

    /// Mở tới trạng thái 4 và đặt CAP.
    fn san_sang(dsm: &mut DsmGia) -> PhienTwain<&mut DsmGia> {
        let mut p = PhienTwain::moi(dsm, std::env::temp_dir()).voi_han_xfer(Duration::from_millis(300));
        p.mo_dsm().unwrap();
        p.mo_ds(&tb()).unwrap();
        p.dat_cap(&ch()).unwrap();
        p
    }

    fn quet(p: &mut PhienTwain<&mut DsmGia>, ra: &Path, so_dau: u32, dung: &AtomicBool) -> (Result<u32, LoiQuet>, Vec<SuKienQuet>) {
        let mut sk = Vec::new();
        let kq = p.quet(&ch(), ra, so_dau, dung, &mut |e| sk.push(e));
        (kq, sk)
    }

    fn trang(sk: &[SuKienQuet]) -> Vec<(PathBuf, MatTrang)> {
        sk.iter().filter_map(|s| if let SuKienQuet::Trang { duong_dan, mat, .. } = s { Some((duong_dan.clone(), *mat)) } else { None }).collect()
    }

    #[test]
    fn thu_tu_chuan_tu_mo_den_dong() {
        let d = thu_muc_thu("chuan");
        let mut dsm = DsmGia::moi(2);
        let mut p = san_sang(&mut dsm);
        let (kq, _) = quet(&mut p, &d, 1, &AtomicBool::new(false));
        assert_eq!(kq, Ok(2));
        p.dong();
        assert_eq!(p.trang_thai(), 1);
        assert_eq!(
            dsm.khung_lenh(),
            [
                (DAT_PARENT, MSG_OPENDSM),
                (DAT_IDENTITY, MSG_OPENDS),
                (DAT_USERINTERFACE, MSG_ENABLEDS),
                (DAT_SETUPFILEXFER, MSG_SET),
                (DAT_IMAGEFILEXFER, MSG_GET),
                (DAT_IMAGEINFO, MSG_GET),
                (DAT_PENDINGXFERS, MSG_ENDXFER),
                (DAT_SETUPFILEXFER, MSG_SET),
                (DAT_IMAGEFILEXFER, MSG_GET),
                (DAT_IMAGEINFO, MSG_GET),
                (DAT_PENDINGXFERS, MSG_ENDXFER),
                (DAT_USERINTERFACE, MSG_DISABLEDS),
                (DAT_IDENTITY, MSG_CLOSEDS),
                (DAT_PARENT, MSG_CLOSEDSM),
            ]
        );
        assert!(!dsm.sai_thu_tu);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn khay_va_hai_mat_dat_truoc_co_che_truyen_va_bat_ds() {
        let mut dsm = DsmGia::moi(1);
        let _ = san_sang(&mut dsm);
        let vt = |m| dsm.vi_tri_cap(m).unwrap();
        assert!(vt(CAP_FEEDERENABLED) < vt(CAP_DUPLEXENABLED));
        assert!(vt(CAP_DUPLEXENABLED) < vt(CAP_AUTOSCAN));
        assert!(vt(CAP_AUTOSCAN) < vt(ICAP_XFERMECH));
        assert!(vt(ICAP_XFERMECH) < vt(ICAP_IMAGEFILEFORMAT));
        assert!(!dsm.sai_thu_tu);
    }

    #[test]
    fn cap_theo_ho_so_va_luon_tat_bo_trang_o_driver() {
        let mut dsm = DsmGia::moi(1);
        let _ = san_sang(&mut dsm);
        let dat = |m| dsm.cap_dat.iter().find(|(c, _)| *c == m).map(|(_, v)| *v);
        assert_eq!(dat(ICAP_AUTODISCARDBLANKPAGES), Some(GiaTri::I16(TWBP_DISABLE)));
        assert_eq!(dat(ICAP_XFERMECH), Some(GiaTri::U16(TWSX_FILE)));
        assert_eq!(dat(ICAP_IMAGEFILEFORMAT), Some(GiaTri::U16(TWFF_JFIF)));
        assert_eq!(dat(ICAP_XRESOLUTION), Some(GiaTri::Fix32(300.0)));
        assert_eq!(dat(ICAP_PIXELTYPE), Some(GiaTri::U16(TWPT_RGB)));
        assert_eq!(dat(ICAP_JPEGQUALITY), Some(GiaTri::I16(80)));
        assert_eq!(dat(CAP_DUPLEXENABLED), Some(GiaTri::Bool(true)));
        assert_eq!(dat(ICAP_AUTOMATICDESKEW), Some(GiaTri::Bool(true)));
        assert_eq!(dat(ICAP_AUTOSIZE), Some(GiaTri::U16(TWAS_AUTO)));
        assert_eq!(dat(CAP_DOUBLEFEEDDETECTION), Some(GiaTri::U16(TWDF_ULTRASONIC)));
    }

    #[test]
    fn kho_giay_dat_icap_supportedsizes_va_tat_tu_kho_khi_co_dinh() {
        for (kho, mong) in [(KhoGiay::TuDong, TWSS_NONE), (KhoGiay::A4, TWSS_A4), (KhoGiay::A3, TWSS_A3)] {
            let mut dsm = DsmGia::moi(1);
            let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
            p.mo_dsm().unwrap();
            p.mo_ds(&tb()).unwrap();
            p.dat_cap(&CauHinhQuet { kho_giay: kho, ..ch() }).unwrap();
            let dat = |m| dsm.cap_dat.iter().find(|(c, _)| *c == m).map(|(_, v)| *v);
            assert_eq!(dat(ICAP_SUPPORTEDSIZES), Some(GiaTri::U16(mong)));
            let tu_dong = kho == KhoGiay::TuDong;
            assert_eq!(dat(ICAP_AUTOSIZE), Some(GiaTri::U16(if tu_dong { TWAS_AUTO } else { TWAS_NONE })));
            assert_eq!(dat(ICAP_AUTOMATICBORDERDETECTION), Some(GiaTri::Bool(tu_dong)));
        }
    }

    #[test]
    fn xam_mot_mat_tat_nghieng_va_tu_kho() {
        let mut dsm = DsmGia::moi(1);
        let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
        p.mo_dsm().unwrap();
        p.mo_ds(&tb()).unwrap();
        let c = CauHinhQuet { mau: Mau::Xam, mat: Mat::MotMat, nghieng: false, tu_kho: false, trung_nap: false, ..ch() };
        p.dat_cap(&c).unwrap();
        let dat = |m| dsm.cap_dat.iter().find(|(c, _)| *c == m).map(|(_, v)| *v);
        assert_eq!(dat(ICAP_PIXELTYPE), Some(GiaTri::U16(TWPT_GRAY)));
        assert_eq!(dat(CAP_DUPLEXENABLED), Some(GiaTri::Bool(false)));
        assert_eq!(dat(ICAP_AUTOMATICDESKEW), Some(GiaTri::Bool(false)));
        assert_eq!(dat(ICAP_AUTOSIZE), Some(GiaTri::U16(TWAS_NONE)));
        assert_eq!(dat(CAP_DOUBLEFEEDDETECTION), None);
    }

    #[test]
    fn cap_tuy_chon_khong_ho_tro_bi_bo_qua_va_ghi_bao_cao() {
        let mut dsm = DsmGia::moi(1);
        dsm.cap_khong_ho_tro = vec![ICAP_AUTOMATICDESKEW, CAP_DOUBLEFEEDDETECTION];
        let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
        p.mo_dsm().unwrap();
        p.mo_ds(&tb()).unwrap();
        let bc = p.dat_cap(&ch()).unwrap();
        assert!(bc.bo_qua.contains(&(ICAP_AUTOMATICDESKEW, TWCC_CAPUNSUPPORTED)));
        assert!(bc.bo_qua.contains(&(CAP_DOUBLEFEEDDETECTION, TWCC_CAPUNSUPPORTED)));
        assert!(bc.da_dat.contains(&ICAP_XFERMECH));
    }

    #[test]
    fn cap_bat_buoc_khong_ho_tro_la_loi() {
        for ma in [ICAP_XFERMECH, ICAP_IMAGEFILEFORMAT, CAP_FEEDERENABLED] {
            let mut dsm = DsmGia::moi(1);
            dsm.cap_khong_ho_tro = vec![ma];
            let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
            p.mo_dsm().unwrap();
            p.mo_ds(&tb()).unwrap();
            assert!(matches!(p.dat_cap(&ch()), Err(LoiQuet::Khac(_))), "cap {ma:#x}");
        }
    }

    #[test]
    fn danh_so_lien_tuc_va_mat_truoc_sau() {
        let d = thu_muc_thu("so");
        let mut dsm = DsmGia::moi(4);
        let mut p = san_sang(&mut dsm);
        let (kq, sk) = quet(&mut p, &d, 10, &AtomicBool::new(false));
        assert_eq!(kq, Ok(4));
        let t = trang(&sk);
        let ten: Vec<_> = t.iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(ten, ["p000010.jpg", "p000011.jpg", "p000012.jpg", "p000013.jpg"]);
        assert_eq!(t.iter().map(|(_, m)| *m).collect::<Vec<_>>(), [MatTrang::Truoc, MatTrang::Sau, MatTrang::Truoc, MatTrang::Sau]);
        for (p, _) in &t {
            assert!(p.exists(), "sự kiện trang chỉ in sau khi file đã ở đúng chỗ");
        }
        assert!(!d.join("p000010.jpg.tmp").exists());
        // Kích thước lấy từ IMAGEINFO
        assert!(matches!(sk[0], SuKienQuet::Trang { rong: 827, cao: 1169, dpi: 300, .. }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn imageinfo_loi_thi_doc_kich_thuoc_tu_header_jpeg() {
        let d = thu_muc_thu("hdr");
        let mut dsm = DsmGia::moi(1);
        dsm.kich_thuoc = None;
        let mut p = san_sang(&mut dsm);
        let (_, sk) = quet(&mut p, &d, 1, &AtomicBool::new(false));
        assert!(matches!(sk[0], SuKienQuet::Trang { rong: 40, cao: 30, dpi: 300, .. }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loi_giua_chung_giu_trang_truoc_va_anh_xa_ma_loi() {
        let cac_loi = [
            (TWCC_PAPERDOUBLEFEED, LoiQuet::NapChong),
            (TWCC_PAPERJAM, LoiQuet::KetGiay),
            (TWCC_NOMEDIA, LoiQuet::HetGiay),
            (TWCC_CHECKDEVICEONLINE, LoiQuet::MatKetNoi),
        ];
        for (cc, mong_doi) in cac_loi {
            let d = thu_muc_thu("loi");
            let mut dsm = DsmGia::moi(5);
            dsm.loi_o_anh = Some((3, cc));
            let mut p = san_sang(&mut dsm);
            let (kq, sk) = quet(&mut p, &d, 1, &AtomicBool::new(false));
            assert_eq!(kq, Err(mong_doi));
            assert_eq!(trang(&sk).len(), 2, "hai trang đầu còn nguyên");
            assert!(d.join("p000002.jpg").exists() && !d.join("p000003.jpg").exists());
            p.dong();
            assert_eq!(p.trang_thai(), 1);
            assert_eq!(dsm.trang_thai, 1, "DSM giả cũng về trạng thái 1");
            assert!(!dsm.sai_thu_tu);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn khay_rong_bao_het_giay_va_khong_bat_ds() {
        let mut dsm = DsmGia::moi(0);
        let mut p = san_sang(&mut dsm);
        let (kq, _) = quet(&mut p, Path::new("/khong/ghi"), 1, &AtomicBool::new(false));
        assert_eq!(kq, Err(LoiQuet::HetGiay));
        p.dong();
        assert!(!dsm.khung_lenh().contains(&(DAT_USERINTERFACE, MSG_ENABLEDS)));
        assert_eq!(dsm.trang_thai, 1);
    }

    #[test]
    fn dung_giua_chung_stopfeeder_giu_trang_da_nhan() {
        let d = thu_muc_thu("dung");
        let dung = Arc::new(AtomicBool::new(false));
        let mut dsm = DsmGia::moi(10);
        dsm.dung_sau = Some((Arc::clone(&dung), 3));
        let mut p = san_sang(&mut dsm);
        let (kq, sk) = quet(&mut p, &d, 1, &dung);
        // 3 trang đã nhận + ảnh quét sẵn trong máy; không nạp tiếp 6 tờ còn lại
        assert_eq!(kq, Ok(4));
        assert_eq!(trang(&sk).len(), 4);
        p.dong();
        assert!(dsm.khung_lenh().contains(&(DAT_PENDINGXFERS, MSG_STOPFEEDER)));
        assert!(!dsm.khung_lenh().contains(&(DAT_PENDINGXFERS, MSG_RESET)));
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dung_khi_ds_khong_co_stopfeeder_thi_reset_va_giu_trang() {
        let d = thu_muc_thu("reset");
        let dung = Arc::new(AtomicBool::new(false));
        let mut dsm = DsmGia::moi(10);
        dsm.ho_tro_stopfeeder = false;
        dsm.dung_sau = Some((Arc::clone(&dung), 2));
        let mut p = san_sang(&mut dsm);
        let (kq, sk) = quet(&mut p, &d, 1, &dung);
        assert_eq!(kq, Ok(2));
        assert_eq!(trang(&sk).len(), 2);
        assert_eq!(p.trang_thai(), 5);
        p.dong();
        assert!(dsm.khung_lenh().contains(&(DAT_PENDINGXFERS, MSG_RESET)));
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ds_im_lang_qua_han_thi_bao_treo_va_van_dong_duoc() {
        let mut dsm = DsmGia::moi(3);
        dsm.im_lang = true;
        let mut p = san_sang(&mut dsm);
        let (kq, _) = quet(&mut p, Path::new("/khong/ghi"), 1, &AtomicBool::new(false));
        assert_eq!(kq, Err(LoiQuet::Treo));
        p.dong();
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
    }

    #[test]
    fn khong_co_may_thi_liet_ke_rong_va_mo_ds_bao_khong_thay_may() {
        let mut dsm = DsmGia::moi(1);
        dsm.may.clear();
        let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
        p.mo_dsm().unwrap();
        assert!(p.liet_ke().unwrap().is_empty());
        assert_eq!(p.mo_ds(&tb()), Err(LoiQuet::KhongThayMay));
        p.dong();
        assert_eq!(dsm.trang_thai, 1);
    }

    #[test]
    fn liet_ke_nhieu_may() {
        let mut dsm = DsmGia::moi(1);
        dsm.may = vec!["A".into(), "B".into(), "C".into()];
        let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
        p.mo_dsm().unwrap();
        let ten: Vec<_> = p.liet_ke().unwrap().into_iter().map(|t| t.ten).collect();
        assert_eq!(ten, ["A", "B", "C"]);
    }

    #[test]
    fn dong_tu_moi_trang_thai_deu_ve_1_va_goi_lai_an_toan() {
        let mut dsm = DsmGia::moi(1);
        {
            let mut p = PhienTwain::moi(&mut dsm, std::env::temp_dir());
            p.mo_dsm().unwrap();
            p.mo_ds(&tb()).unwrap();
            p.dat_cap(&ch()).unwrap();
            p.dong();
            p.dong();
            assert_eq!(p.trang_thai(), 1);
        }
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
    }

    #[test]
    fn duong_dan_tieng_viet_ghi_tam_o_thu_muc_ascii_roi_chuyen_ve_lo() {
        let tam = Path::new("/ascii/tam");
        let (ghi, dich) = duong_dan_ghi(Path::new("/du lieu/lo 1"), 5, tam);
        assert_eq!((ghi, dich), (PathBuf::from("/du lieu/lo 1/p000005.jpg.tmp"), PathBuf::from("/du lieu/lo 1/p000005.jpg")));
        let (ghi, dich) = duong_dan_ghi(Path::new("/dữ liệu/lô 1"), 5, tam);
        assert_eq!(ghi, PathBuf::from("/ascii/tam/p000005.jpg.tmp"));
        assert_eq!(dich, PathBuf::from("/dữ liệu/lô 1/p000005.jpg"));
    }

    #[test]
    fn quet_voi_thu_muc_tieng_viet_van_ra_dung_file() {
        let goc = thu_muc_thu("viet");
        let d = goc.join("Tài liệu số");
        let tam = goc.join("tam");
        let mut dsm = DsmGia::moi(2);
        let mut p = PhienTwain::moi(&mut dsm, tam.clone()).voi_han_xfer(Duration::from_millis(300));
        p.mo_dsm().unwrap();
        p.mo_ds(&tb()).unwrap();
        p.dat_cap(&ch()).unwrap();
        let mut sk = Vec::new();
        assert_eq!(p.quet(&ch(), &d, 1, &AtomicBool::new(false), &mut |e| sk.push(e)), Ok(2));
        assert!(d.join("p000001.jpg").exists() && d.join("p000002.jpg").exists());
        assert_eq!(std::fs::read_dir(&tam).unwrap().count(), 0, "thư mục tạm không còn file");
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn ma_loi_la_khac_duoc_ghi_nguyen_ma() {
        assert!(matches!(loi_tu_ma(TWRC_FAILURE, Some(99)), LoiQuet::Khac(s) if s.contains("99")));
        assert_eq!(loi_tu_ma(TWRC_FAILURE, Some(TWCC_NODS)), LoiQuet::KhongThayMay);
    }
}
