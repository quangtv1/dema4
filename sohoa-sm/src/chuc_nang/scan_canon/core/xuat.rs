//! Xuất PDF từ lô: ghép nguyên khối các JPEG đã quét (không nén lại), chia file theo hồ sơ, đặt tên không ghi đè,
//! ghi an toàn, và trừ một lượt license cho mỗi PDF ghi ra (`cap_luot` trước khi ghi, `xong_luot(true)` sau khi
//! ghi xong, `xong_luot(false)` hoàn lượt khi ghi lỗi).
//!
//! Khổ trang (điểm) = điểm ảnh / dpi × 72. dpi lấy từ mật độ JFIF khi hợp lý (đơn vị dpi, 100..=1200), không thì
//! dpi của hồ sơ. Sự kiện trang của máy có báo dpi nhưng lô không lưu lại, nên không dùng được ở bước này.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

use mupdf::pdf::{PdfDocument, PdfWriteOptions};

use super::ho_so::{ChiaFile, HoSoQuet};
use super::lo::{Lo, Nhan, TrangLo};
use super::may_quet::doc_kich_thuoc_jpeg;
use crate::chung::license::{LanChay, QuyetDinh};
use crate::chung::pdf::ghi_anh::them_trang_anh;
use crate::giao_dien::gan_day::TinhTrang;

/// Lỗi báo khi người dùng bấm Hủy.
pub const DA_DUNG: &str = "đã dừng";
/// Số lần thử số tên kế tiếp khi file đích vừa bị ai đó tạo mất.
const SO_LAN_THU_TEN: u32 = 50;

/// Các trang của lô ra chung một PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NhomFile {
    /// File JPEG các trang đưa vào PDF, theo thứ tự lô (đã bỏ trang B).
    pub giu: Vec<PathBuf>,
    /// Tên file của mọi trang thuộc nhóm, kể cả trang B bị bỏ: xoá khỏi lô khi nhóm đã xuất.
    pub thuoc: Vec<String>,
}

/// Chia lô thành các nhóm, mỗi nhóm một PDF. Nhóm không còn trang nào sau khi bỏ trang B thì không có.
pub fn chia(lo: &Lo, ho_so: &HoSoQuet) -> Vec<NhomFile> {
    let mut cac: Vec<(u32, Vec<&TrangLo>)> = Vec::new();
    for t in &lo.trang {
        let khoa = match ho_so.chia {
            ChiaFile::MoiLanNap => t.lan_nap,
            ChiaFile::GopToiKhiLuu => 0,
        };
        match cac.iter_mut().find(|(k, _)| *k == khoa) {
            Some((_, ds)) => ds.push(t),
            None => cac.push((khoa, vec![t])),
        }
    }
    cac.into_iter()
        .filter_map(|(_, ds)| {
            let giu: Vec<PathBuf> = ds.iter().filter(|t| t.nhan != Some(Nhan::Trang)).map(|t| lo.duong_dan_trang(t)).collect();
            (!giu.is_empty()).then(|| NhomFile { giu, thuoc: ds.iter().map(|t| t.tep.clone()).collect() })
        })
        .collect()
}

/// Thay ký tự cấm của tên file Windows (và ký tự điều khiển) bằng `_`; bỏ dấu chấm / cách ở cuối.
fn lam_sach_ten(ten: &str) -> String {
    let s: String = ten.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    s.trim().trim_end_matches(['.', ' ']).to_string()
}

/// Tiền tố tên file: theo hồ sơ, trống thì `scan_<yyyyMMdd>`.
fn tien_to_xuat(ho_so: &HoSoQuet) -> String {
    let t = lam_sach_ten(&ho_so.tien_to);
    if t.is_empty() {
        format!("scan_{}", chrono::Local::now().format("%Y%m%d"))
    } else {
        t
    }
}

/// Số `NNNN` trong tên `<tiền tố>_NNNN.pdf` (đuôi không phân biệt hoa thường; tiền tố so không phân biệt hoa thường
/// vì ổ Windows / macOS mặc định không phân biệt).
fn so_trong_ten(ten: &str, tien_to: &str) -> Option<u32> {
    ten.get(..tien_to.len()).filter(|d| d.eq_ignore_ascii_case(tien_to))?;
    let con = ten[tien_to.len()..].strip_prefix('_')?;
    let so = con.get(..con.len().checked_sub(4)?).filter(|_| con[con.len() - 4..].eq_ignore_ascii_case(".pdf"))?;
    (!so.is_empty() && so.bytes().all(|b| b.is_ascii_digit())).then(|| so.parse().ok()).flatten()
}

fn duong_dan_so(thu_muc: &Path, tien_to: &str, so: u32) -> PathBuf {
    thu_muc.join(format!("{}_{so:04}.pdf", lam_sach_ten(tien_to)))
}

/// File đích kế tiếp: số nhỏ nhất lớn hơn mọi số đang có trong thư mục (không ghi đè file có sẵn).
pub fn ten_tiep(thu_muc: &Path, tien_to: &str) -> PathBuf {
    let tien_to = lam_sach_ten(tien_to);
    let max = std::fs::read_dir(thu_muc)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| so_trong_ten(&e.file_name().to_string_lossy(), &tien_to))
        .max()
        .unwrap_or(0);
    duong_dan_so(thu_muc, &tien_to, max + 1)
}

/// Mật độ JFIF (điểm ảnh / inch) nếu có và hợp lý.
fn dpi_jfif(b: &[u8]) -> Option<u32> {
    // SOI, APP0 (FFE0), độ dài, "JFIF\0", phiên bản (2), đơn vị (1), Xdensity (2), Ydensity (2)
    if b.len() < 18 || b[..2] != [0xff, 0xd8] || b[2..4] != [0xff, 0xe0] || &b[6..11] != b"JFIF\0" || b[13] != 1 {
        return None;
    }
    let (x, y) = (u16::from_be_bytes([b[14], b[15]]) as u32, u16::from_be_bytes([b[16], b[17]]) as u32);
    (x == y && (100..=1200).contains(&x)).then_some(x)
}

/// Thông số của một PDF vừa ghi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThongKe {
    pub so_trang: u32,
    pub so_byte: u64,
}

/// Dựng PDF trong bộ nhớ từ các JPEG của `nhom`; kiểm `dung` giữa các trang.
fn dung_pdf(nhom: &NhomFile, dpi_ho_so: u32, dung: &AtomicBool) -> Result<Vec<u8>, String> {
    let loi = |e: mupdf::Error| e.to_string();
    let mut doc = PdfDocument::new();
    for (i, tep) in nhom.giu.iter().enumerate() {
        if dung.load(Ordering::Relaxed) {
            return Err(DA_DUNG.into());
        }
        let bytes = std::fs::read(tep).map_err(|e| format!("{}: {e}", tep.display()))?;
        let (rong, cao) = doc_kich_thuoc_jpeg(tep).ok_or_else(|| format!("{}: không phải ảnh JPEG", tep.display()))?;
        let dpi = dpi_jfif(&bytes).unwrap_or(dpi_ho_so.max(1)) as f32;
        let anh = mupdf::Image::from_bytes(&bytes).map_err(|e| format!("{}: {e}", tep.display()))?;
        them_trang_anh(&mut doc, i, rong as f32 / dpi * 72.0, cao as f32 / dpi * 72.0, &anh)?;
    }
    let mut tuy_chon = PdfWriteOptions::default();
    tuy_chon.set_compress(true);
    let mut ra = Vec::new();
    doc.write_to_with_options(&mut ra, tuy_chon).map_err(loi)?;
    Ok(ra)
}

/// Ghi `noi_dung` thành `dich` qua file tạm rồi tạo liên kết cứng / đổi tên: nếu `dich` đã có (người khác vừa tạo)
/// thì báo `AlreadyExists` thay vì ghi đè.
fn ghi_khong_de(dich: &Path, noi_dung: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut ten = dich.as_os_str().to_owned();
    ten.push(".scan.tmp");
    let tam = PathBuf::from(ten);
    let kq = (|| {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(noi_dung)?;
        f.sync_all()?;
        drop(f);
        // Liên kết cứng chỉ thành công khi đích chưa có; ổ không hỗ trợ (FAT, ổ mạng) thì kiểm tồn tại rồi đổi tên
        match std::fs::hard_link(&tam, dich) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
            Err(_) if dich.exists() => Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists)),
            Err(_) => std::fs::rename(&tam, dich),
        }
    })();
    let _ = std::fs::remove_file(&tam);
    kq
}

/// Ghi PDF của `nhom` vào `thu_muc` với tiền tố `tien_to` ở số tên kế tiếp còn trống.
pub fn ghi_pdf(nhom: &NhomFile, thu_muc: &Path, tien_to: &str, dpi_ho_so: u32, dung: &AtomicBool) -> Result<(PathBuf, ThongKe), String> {
    let noi_dung = dung_pdf(nhom, dpi_ho_so, dung)?;
    std::fs::create_dir_all(thu_muc).map_err(|e| format!("{}: {e}", thu_muc.display()))?;
    let mut so = so_ke_tiep(thu_muc, tien_to);
    for _ in 0..SO_LAN_THU_TEN {
        let dich = duong_dan_so(thu_muc, tien_to, so);
        match ghi_khong_de(&dich, &noi_dung) {
            Ok(()) => return Ok((dich, ThongKe { so_trang: nhom.giu.len() as u32, so_byte: noi_dung.len() as u64 })),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => so += 1,
            Err(e) => return Err(format!("{}: {e}", dich.display())),
        }
    }
    Err(format!("không chọn được tên file trống trong {}", thu_muc.display()))
}

fn so_ke_tiep(thu_muc: &Path, tien_to: &str) -> u32 {
    let ten_tiep = ten_tiep(thu_muc, tien_to);
    ten_tiep.file_name().and_then(|n| so_trong_ten(&n.to_string_lossy(), &lam_sach_ten(tien_to))).unwrap_or(1)
}

/// Tiến độ xuất: số PDF đã ghi / tổng số PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TienDoXuat {
    pub xong: usize,
    pub tong: usize,
}

/// Kết quả một lần xuất.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct KetQuaXuat {
    pub da_ghi: Vec<PathBuf>,
    /// Tổng số trang trong các PDF đã ghi.
    pub so_trang: u32,
    /// Tên file ảnh (trong lô) thuộc các nhóm đã xuất xong: xoá khỏi lô.
    pub tep_da_xuat: Vec<String>,
    /// Hết lượt license: dừng ở đây, các nhóm sau chưa ghi.
    pub dung_vi: Option<QuyetDinh>,
    pub loi: Option<String>,
    /// Mọi nhóm đã ghi xong (không dừng vì hết lượt, lỗi hay Hủy).
    pub xong_het: bool,
}

impl KetQuaXuat {
    /// Tình trạng cho dòng Gần đây: "N file · M trang".
    pub fn tinh_trang(&self) -> TinhTrang {
        let n = self.da_ghi.len() as u32;
        TinhTrang { chu: format!("{n} file · {} trang", self.so_trang), xong: n, tong: n, loi: self.loi.is_some() }
    }
}

fn loi_chua_xac_nhan(n: usize) -> String {
    format!("Còn {n} trang nghi trắng chưa xác nhận — gán nhãn B hoặc C rồi mới lưu")
}

/// Ghi lần lượt từng nhóm; mỗi nhóm một lượt license.
fn xuat_cac_nhom(
    nhom: &[NhomFile],
    ho_so: &HoSoQuet,
    cap_luot: &dyn Fn() -> Result<LanChay, QuyetDinh>,
    xong_luot: &dyn Fn(&LanChay, bool),
    dung: &AtomicBool,
    gui: &dyn Fn(TienDoXuat),
) -> KetQuaXuat {
    let mut kq = KetQuaXuat::default();
    let dich = ho_so.thu_muc_dich.trim();
    if dich.is_empty() {
        kq.loi = Some("Chưa chọn thư mục lưu PDF".into());
        return kq;
    }
    let (dich, tien_to) = (Path::new(dich), tien_to_xuat(ho_so));
    let tong = nhom.len();
    gui(TienDoXuat { xong: 0, tong });
    for n in nhom {
        if dung.load(Ordering::Relaxed) {
            kq.loi = Some(DA_DUNG.into());
            return kq;
        }
        let lan = match cap_luot() {
            Ok(l) => l,
            Err(qd) => {
                kq.dung_vi = Some(qd);
                return kq;
            }
        };
        match ghi_pdf(n, dich, &tien_to, ho_so.dpi, dung) {
            Ok((p, tk)) => {
                xong_luot(&lan, true);
                kq.da_ghi.push(p);
                kq.so_trang += tk.so_trang;
                kq.tep_da_xuat.extend(n.thuoc.iter().cloned());
                gui(TienDoXuat { xong: kq.da_ghi.len(), tong });
            }
            Err(e) => {
                xong_luot(&lan, false);
                kq.loi = Some(e);
                return kq;
            }
        }
    }
    kq.xong_het = true;
    kq
}

/// Xuất cả lô ra PDF (chạy trên luồng nền: `cap_luot` có thể chờ trạm license tới 20 giây). Còn trang nghi trắng chưa
/// xác nhận thì không ghi gì và không trừ lượt.
pub fn xuat_lo(
    lo: &Lo,
    ho_so: &HoSoQuet,
    cap_luot: &dyn Fn() -> Result<LanChay, QuyetDinh>,
    xong_luot: &dyn Fn(&LanChay, bool),
    dung: &AtomicBool,
    gui: &dyn Fn(TienDoXuat),
) -> KetQuaXuat {
    let chua = lo.chua_xac_nhan();
    if chua > 0 {
        return KetQuaXuat { loi: Some(loi_chua_xac_nhan(chua)), ..Default::default() };
    }
    let mut kq = xuat_cac_nhom(&chia(lo, ho_so), ho_so, cap_luot, xong_luot, dung, gui);
    // Lô chỉ toàn trang B: không có PDF nào để ghi, coi như đã xong
    kq.xong_het = kq.xong_het && kq.loi.is_none();
    kq
}

/// Áp kết quả vào lô: xuất xong hết thì xoá lô tạm (trả `true`); xuất dở thì bỏ các trang đã xuất, giữ phần còn lại.
pub fn ap_ket_qua_vao_lo(lo: &mut Lo, kq: &KetQuaXuat) -> std::io::Result<bool> {
    if kq.xong_het {
        Lo::xoa(&lo.thu_muc)?;
        return Ok(true);
    }
    if kq.tep_da_xuat.is_empty() {
        return Ok(false);
    }
    lo.trang.retain(|t| !kq.tep_da_xuat.contains(&t.tep));
    for tep in &kq.tep_da_xuat {
        let _ = std::fs::remove_file(lo.thu_muc.join(tep));
    }
    lo.danh_dau_da_doi();
    lo.ghi()?;
    Ok(false)
}

/// Sự kiện từ luồng xuất nền.
pub enum SuKienXuat {
    TienDo(TienDoXuat),
    Xong(KetQuaXuat),
}

/// Việc xuất đang chạy nền: nhận sự kiện bằng `nhan`, `huy()` để dừng (PDF đang ghi dở bị bỏ, PDF đã ghi giữ nguyên).
pub struct XuatNen {
    pub nhan: Receiver<SuKienXuat>,
    dung: Arc<AtomicBool>,
}

impl XuatNen {
    pub fn huy(&self) {
        self.dung.store(true, Ordering::Relaxed);
    }
}

pub type CapLuot = Arc<dyn Fn() -> Result<LanChay, QuyetDinh> + Send + Sync>;
pub type XongLuot = Arc<dyn Fn(&LanChay, bool) + Send + Sync>;

/// Bắt đầu xuất ở luồng nền. Chia nhóm và kiểm nghi trắng ngay trên luồng gọi (nhanh); ghi PDF và xin lượt ở luồng nền.
/// `danh_thuc` gọi sau mỗi sự kiện (vd `ctx.request_repaint()`).
pub fn xuat_nen(lo: &Lo, ho_so: &HoSoQuet, cap_luot: CapLuot, xong_luot: XongLuot, danh_thuc: Arc<dyn Fn() + Send + Sync>) -> XuatNen {
    let (gui_sk, nhan): (Sender<SuKienXuat>, Receiver<SuKienXuat>) = std::sync::mpsc::channel();
    let dung = Arc::new(AtomicBool::new(false));
    let chua = lo.chua_xac_nhan();
    if chua > 0 {
        let _ = gui_sk.send(SuKienXuat::Xong(KetQuaXuat { loi: Some(loi_chua_xac_nhan(chua)), ..Default::default() }));
        return XuatNen { nhan, dung };
    }
    let (nhom, ho_so, dung2) = (chia(lo, ho_so), ho_so.clone(), dung.clone());
    let chuyen = gui_sk.clone();
    let ket_qua = std::thread::Builder::new().name("scan-canon-xuat".into()).spawn(move || {
        let tien_do = |t: TienDoXuat| {
            let _ = chuyen.send(SuKienXuat::TienDo(t));
            danh_thuc();
        };
        // Panic khi ghi PDF vẫn báo Xong (kèm lỗi) để màn Scan không đứng ở "Đang xuất"
        let kq = crate::chung::chan_panic::chay("xuất PDF", || Ok(xuat_cac_nhom(&nhom, &ho_so, &*cap_luot, &*xong_luot, &dung2, &tien_do)))
            .unwrap_or_else(|e| KetQuaXuat { loi: Some(e), ..Default::default() });
        let _ = chuyen.send(SuKienXuat::Xong(kq));
        danh_thuc();
    });
    if let Err(e) = ket_qua {
        let _ = gui_sk.send(SuKienXuat::Xong(KetQuaXuat { loi: Some(format!("không tạo được luồng xuất: {e}")), ..Default::default() }));
    }
    XuatNen { nhan, dung }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::chuc_nang::scan_canon::core::gia::{sinh_jpeg, KieuTrang};
    use crate::chuc_nang::scan_canon::core::lo::LoaiMay;
    use crate::chuc_nang::scan_canon::core::may_quet::{ten_tep_trang, MatTrang, Mau};
    use crate::chung::license::{ChucNang, TrangThaiLan};

    fn goc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_xuat_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Lô có các trang `(lần nạp, nhãn)`; ảnh là JPEG A4 100 dpi thật.
    fn lo_mau(goc: &Path, trang: &[(u32, Option<Nhan>)]) -> Lo {
        let mut lo = Lo::moi_trong(goc, HoSoQuet::mac_dinh()).unwrap();
        for (i, (lan, nhan)) in trang.iter().enumerate() {
            let tep = ten_tep_trang(i as u32 + 1);
            std::fs::write(lo.thu_muc.join(&tep), sinh_jpeg(KieuTrang::ChuDam, 100, Mau::Mau, 80).unwrap()).unwrap();
            let mut t = TrangLo::moi(tep, MatTrang::Truoc, LoaiMay::NoiDung, *lan);
            t.nhan = *nhan;
            lo.them_trang(t);
        }
        lo
    }

    fn ho_so(dich: &Path, chia: ChiaFile) -> HoSoQuet {
        HoSoQuet { thu_muc_dich: dich.display().to_string(), chia, tien_to: "scan".into(), dpi: 100, ..HoSoQuet::mac_dinh() }
    }

    fn lan() -> LanChay {
        LanChay { ma: "m".into(), cn: ChucNang::ScanCanon, luc: String::new(), trang_thai: TrangThaiLan::DatCho }
    }

    #[test]
    fn chia_theo_lan_nap_bo_nhom_toan_trang_b_va_gop_ca_lo() {
        let g = goc_tam("chia");
        let b = Some(Nhan::Trang);
        let lo = lo_mau(&g, &[(1, None), (1, None), (2, b), (2, b), (3, None), (3, b)]);
        let moi = chia(&lo, &ho_so(&g, ChiaFile::MoiLanNap));
        assert_eq!(moi.len(), 2, "lần nạp 2 toàn trang B không ra PDF");
        assert_eq!((moi[0].giu.len(), moi[1].giu.len()), (2, 1), "trang B bị loại");
        assert_eq!(moi[1].thuoc.len(), 2, "trang B vẫn thuộc nhóm để xoá khỏi lô");
        assert_eq!(moi[0].giu[0], lo.thu_muc.join("p000001.jpg"));
        let gop = chia(&lo, &ho_so(&g, ChiaFile::GopToiKhiLuu));
        assert_eq!(gop.len(), 1);
        assert_eq!((gop[0].giu.len(), gop[0].thuoc.len()), (3, 6));
        assert!(chia(&lo_mau(&goc_tam("chia_b"), &[(1, b)]), &ho_so(&g, ChiaFile::GopToiKhiLuu)).is_empty());
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn ten_tiep_khong_ghi_de_va_loc_ky_tu_cam() {
        let d = goc_tam("ten");
        assert_eq!(ten_tiep(&d, "scan"), d.join("scan_0001.pdf"));
        for f in ["scan_0001.pdf", "scan_0007.PDF", "scan_abc.pdf", "khac_0099.pdf", "scan_0003.txt"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        assert_eq!(ten_tiep(&d, "scan"), d.join("scan_0008.pdf"));
        assert_eq!(ten_tiep(&d, "SCAN"), d.join("SCAN_0008.pdf"), "tiền tố không phân biệt hoa thường: không đè file có sẵn");
        assert_eq!(ten_tiep(&d, "hồ:sơ?1"), d.join("hồ_sơ_1_0001.pdf"));
        assert_eq!(lam_sach_ten("a<b>c|d*e\"f/g\\h"), "a_b_c_d_e_f_g_h");
        assert_eq!(lam_sach_ten("  tên.. "), "tên");
        let mut hs = HoSoQuet::mac_dinh();
        hs.tien_to = "  ".into();
        assert!(tien_to_xuat(&hs).starts_with("scan_20"), "trống → scan_<ngày>");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn so_trong_ten_chi_nhan_dung_dinh_dang() {
        assert_eq!(so_trong_ten("scan_0012.pdf", "scan"), Some(12));
        assert_eq!(so_trong_ten("scan_12345.pdf", "scan"), Some(12345));
        for ten in ["scan_.pdf", "scan0001.pdf", "scan_00x1.pdf", "scan_0001.pdf.tmp", "xscan_0001.pdf", "sc"] {
            assert_eq!(so_trong_ten(ten, "scan"), None, "{ten}");
        }
    }

    #[test]
    fn ghi_pdf_ba_trang_doc_lai_duoc_dung_kho_va_khong_nen_lai() {
        let g = goc_tam("ghi");
        let lo = lo_mau(&g, &[(1, None), (1, None), (1, None)]);
        let nhom = chia(&lo, &ho_so(&g, ChiaFile::GopToiKhiLuu)).remove(0);
        let ra = g.join("ra");
        let (p, tk) = ghi_pdf(&nhom, &ra, "scan", 100, &AtomicBool::new(false)).unwrap();
        assert_eq!(p, ra.join("scan_0001.pdf"));
        let tong_jpeg: u64 = nhom.giu.iter().map(|f| std::fs::metadata(f).unwrap().len()).sum();
        let kich = std::fs::metadata(&p).unwrap().len();
        assert_eq!((tk.so_trang, tk.so_byte), (3, kich));
        assert!(kich >= tong_jpeg && (kich as f64) <= tong_jpeg as f64 * 1.02 + 3000.0, "pdf {kich} / jpeg {tong_jpeg}");
        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        assert_eq!(doc.page_count().unwrap(), 3);
        let k = doc.load_page(0).unwrap().bounds().unwrap();
        // A4 ở 100 dpi: 827 × 1169 px → 595,4 × 841,7 pt
        assert!(((k.x1 - k.x0) - 827.0 / 100.0 * 72.0).abs() < 0.1 && ((k.y1 - k.y0) - 1169.0 / 100.0 * 72.0).abs() < 0.1, "{k:?}");
        assert!(!ra.join("scan_0001.pdf.scan.tmp").exists(), "không để lại file tạm");
        // Lần ghi sau không đè
        let (p2, _) = ghi_pdf(&nhom, &ra, "scan", 100, &AtomicBool::new(false)).unwrap();
        assert_eq!(p2, ra.join("scan_0002.pdf"));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn kho_trang_theo_dpi_ho_so_khi_khong_co_mat_do_jfif_va_theo_jfif_khi_co() {
        let g = goc_tam("dpi");
        let lo = lo_mau(&g, &[(1, None)]);
        let nhom = chia(&lo, &ho_so(&g, ChiaFile::GopToiKhiLuu)).remove(0);
        assert_eq!(dpi_jfif(&std::fs::read(&nhom.giu[0]).unwrap()), None, "ảnh mẫu không ghi mật độ");
        let rong_pt = |p: &Path| PdfDocument::open(p.to_str().unwrap()).unwrap().load_page(0).unwrap().bounds().map(|k| k.x1 - k.x0).unwrap();
        // Hồ sơ báo 200 dpi → ảnh 827 px rộng 297,7 pt
        let (p, _) = ghi_pdf(&nhom, &g.join("ra"), "scan", 200, &AtomicBool::new(false)).unwrap();
        assert!((rong_pt(&p) - 827.0 / 200.0 * 72.0).abs() < 0.1);
        // JPEG có mật độ 300 dpi thắng hồ sơ
        let mut bytes = Vec::new();
        let mut bm = jpeg_encoder::Encoder::new(&mut bytes, 80);
        bm.set_density(jpeg_encoder::PixelDensity::dpi(300));
        bm.encode(&vec![200u8; 900 * 600], 900, 600, jpeg_encoder::ColorType::Luma).unwrap();
        let tep = g.join("co_mat_do.jpg");
        std::fs::write(&tep, &bytes).unwrap();
        let (p2, _) = ghi_pdf(&NhomFile { giu: vec![tep], thuoc: vec![] }, &g.join("ra"), "scan", 100, &AtomicBool::new(false)).unwrap();
        assert!((rong_pt(&p2) - 900.0 / 300.0 * 72.0).abs() < 0.1, "{}", rong_pt(&p2));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn dpi_jfif_chi_nhan_gia_tri_hop_ly() {
        let jfif = |don_vi: u8, x: u16, y: u16| {
            let mut b = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, don_vi];
            b.extend(x.to_be_bytes());
            b.extend(y.to_be_bytes());
            b.extend([0, 0]);
            b
        };
        assert_eq!(dpi_jfif(&jfif(1, 300, 300)), Some(300));
        assert_eq!(dpi_jfif(&jfif(0, 300, 300)), None, "đơn vị không phải dpi");
        assert_eq!(dpi_jfif(&jfif(1, 72, 72)), None, "72 là giá trị mặc định của thư viện, không đáng tin");
        assert_eq!(dpi_jfif(&jfif(1, 300, 200)), None, "hai trục khác nhau");
        assert_eq!(dpi_jfif(b"khong phai jpeg"), None);
    }

    #[test]
    fn ghi_pdf_dung_giua_chung_khong_de_file() {
        let g = goc_tam("dung");
        let lo = lo_mau(&g, &[(1, None), (1, None)]);
        let nhom = chia(&lo, &ho_so(&g, ChiaFile::GopToiKhiLuu)).remove(0);
        let ra = g.join("ra");
        assert_eq!(ghi_pdf(&nhom, &ra, "scan", 100, &AtomicBool::new(true)).unwrap_err(), DA_DUNG);
        assert!(!ra.exists() || std::fs::read_dir(&ra).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn ghi_khong_de_bao_loi_khi_dich_da_co() {
        let g = goc_tam("khong_de");
        let f = g.join("a.pdf");
        std::fs::write(&f, b"cu").unwrap();
        let e = ghi_khong_de(&f, b"moi").unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&f).unwrap(), b"cu");
        assert!(!g.join("a.pdf.scan.tmp").exists());
        ghi_khong_de(&g.join("b.pdf"), b"moi").unwrap();
        assert_eq!(std::fs::read(g.join("b.pdf")).unwrap(), b"moi");
        let _ = std::fs::remove_dir_all(&g);
    }

    /// Quota giả: đếm số lần cấp / hoàn, tuỳ chọn hết lượt từ lần cấp thứ `het_tu`.
    struct LuotGia {
        cap: RefCell<u32>,
        ghi_nhan: RefCell<Vec<bool>>,
        het_tu: Option<u32>,
    }

    impl LuotGia {
        fn moi(het_tu: Option<u32>) -> Self {
            Self { cap: RefCell::new(0), ghi_nhan: RefCell::new(Vec::new()), het_tu }
        }
        fn cap_luot(&self) -> Result<LanChay, QuyetDinh> {
            *self.cap.borrow_mut() += 1;
            if self.het_tu.is_some_and(|n| *self.cap.borrow() >= n) {
                return Err(QuyetDinh::HetLuot(ChucNang::ScanCanon));
            }
            Ok(lan())
        }
    }

    fn xuat(lo: &Lo, hs: &HoSoQuet, q: &LuotGia) -> KetQuaXuat {
        xuat_lo(lo, hs, &|| q.cap_luot(), &|_, ok| q.ghi_nhan.borrow_mut().push(ok), &AtomicBool::new(false), &|_| {})
    }

    #[test]
    fn moi_pdf_mot_luot_va_lo_xoa_sau_khi_xuat_het() {
        let g = goc_tam("quota3");
        let mut lo = lo_mau(&g, &[(1, None), (2, None), (3, None)]);
        let hs = ho_so(&g.join("ra"), ChiaFile::MoiLanNap);
        let q = LuotGia::moi(None);
        let kq = xuat(&lo, &hs, &q);
        assert_eq!((*q.cap.borrow(), q.ghi_nhan.borrow().clone()), (3, vec![true; 3]));
        assert_eq!((kq.da_ghi.len(), kq.so_trang, kq.xong_het, kq.dung_vi.is_none(), kq.loi.is_none()), (3, 3, true, true, true));
        assert_eq!(kq.tinh_trang(), TinhTrang { chu: "3 file · 3 trang".into(), xong: 3, tong: 3, loi: false });
        let thu_muc_lo = lo.thu_muc.clone();
        assert!(ap_ket_qua_vao_lo(&mut lo, &kq).unwrap());
        assert!(!thu_muc_lo.exists(), "lô tạm đã xoá");
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn het_luot_giua_chung_giu_file_da_ghi_va_phan_con_lai_trong_lo() {
        let g = goc_tam("het_luot");
        let mut lo = lo_mau(&g, &[(1, None), (2, None), (3, None)]);
        let hs = ho_so(&g.join("ra"), ChiaFile::MoiLanNap);
        let q = LuotGia::moi(Some(2));
        let kq = xuat(&lo, &hs, &q);
        assert_eq!(kq.da_ghi.len(), 1);
        assert_eq!(kq.dung_vi, Some(QuyetDinh::HetLuot(ChucNang::ScanCanon)));
        assert!(!kq.xong_het && kq.loi.is_none());
        assert_eq!(q.ghi_nhan.borrow().clone(), vec![true], "chỉ PDF đã ghi mới tính lượt");
        assert!(!ap_ket_qua_vao_lo(&mut lo, &kq).unwrap());
        let con: Vec<&str> = lo.trang.iter().map(|t| t.tep.as_str()).collect();
        assert_eq!(con, ["p000002.jpg", "p000003.jpg"], "lô còn trang của nhóm 2–3");
        assert!(!lo.thu_muc.join("p000001.jpg").exists() && lo.thu_muc.join("p000002.jpg").exists());
        assert_eq!(Lo::doc(&lo.thu_muc).unwrap().trang.len(), 2, "lô.json đã ghi lại");
        // Có lượt trở lại: xuất tiếp phần còn lại, tên nối tiếp không đè
        let kq2 = xuat(&lo, &hs, &LuotGia::moi(None));
        assert_eq!(kq2.da_ghi, [g.join("ra/scan_0002.pdf"), g.join("ra/scan_0003.pdf")]);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn ghi_loi_thi_hoan_luot_va_dung() {
        let g = goc_tam("loi_ghi");
        let mut lo = lo_mau(&g, &[(1, None), (2, None)]);
        // Nhóm 2 mất file ảnh giữa chừng → ghi lỗi
        std::fs::remove_file(lo.thu_muc.join("p000002.jpg")).unwrap();
        let hs = ho_so(&g.join("ra"), ChiaFile::MoiLanNap);
        let q = LuotGia::moi(None);
        let kq = xuat(&lo, &hs, &q);
        assert_eq!(q.ghi_nhan.borrow().clone(), vec![true, false], "PDF lỗi hoàn lượt");
        assert_eq!((kq.da_ghi.len(), kq.xong_het), (1, false));
        assert!(kq.loi.as_deref().is_some_and(|l| l.contains("p000002.jpg")), "{:?}", kq.loi);
        assert!(kq.tinh_trang().loi);
        assert!(!ap_ket_qua_vao_lo(&mut lo, &kq).unwrap());
        assert_eq!(lo.trang.len(), 1);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn con_nghi_trang_chua_xac_nhan_thi_khong_ghi_va_khong_tru_luot() {
        let g = goc_tam("chua_xn");
        let mut lo = lo_mau(&g, &[(1, None), (1, None)]);
        lo.trang[1].loai_may = LoaiMay::Nghi;
        let q = LuotGia::moi(None);
        let kq = xuat(&lo, &ho_so(&g.join("ra"), ChiaFile::GopToiKhiLuu), &q);
        assert!(kq.loi.as_deref().is_some_and(|l| l.contains("1 trang nghi trắng")), "{:?}", kq.loi);
        assert_eq!((*q.cap.borrow(), kq.da_ghi.len()), (0, 0));
        assert!(!g.join("ra").exists());
        lo.trang[1].nhan = Some(Nhan::NoiDung);
        assert!(xuat(&lo, &ho_so(&g.join("ra"), ChiaFile::GopToiKhiLuu), &LuotGia::moi(None)).xong_het);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn lan_nap_toan_trang_b_khong_ra_pdf_khong_tru_luot() {
        let g = goc_tam("toan_b");
        let b = Some(Nhan::Trang);
        let lo = lo_mau(&g, &[(1, None), (2, b), (2, b)]);
        let q = LuotGia::moi(None);
        let kq = xuat(&lo, &ho_so(&g.join("ra"), ChiaFile::MoiLanNap), &q);
        assert_eq!((*q.cap.borrow(), kq.da_ghi.len(), kq.xong_het), (1, 1, true));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn thieu_thu_muc_dich_thi_bao_loi_khong_tru_luot() {
        let g = goc_tam("khong_dich");
        let lo = lo_mau(&g, &[(1, None)]);
        let q = LuotGia::moi(None);
        let kq = xuat(&lo, &HoSoQuet { thu_muc_dich: " ".into(), ..ho_so(&g, ChiaFile::GopToiKhiLuu) }, &q);
        assert!(kq.loi.is_some() && *q.cap.borrow() == 0 && !kq.xong_het);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn huy_truoc_nhom_ke_tiep_dung_ngay() {
        let g = goc_tam("huy");
        let lo = lo_mau(&g, &[(1, None), (2, None)]);
        let dung = AtomicBool::new(false);
        let q = LuotGia::moi(None);
        let kq = xuat_lo(&lo, &ho_so(&g.join("ra"), ChiaFile::MoiLanNap), &|| q.cap_luot(), &|_, ok| q.ghi_nhan.borrow_mut().push(ok), &dung, &|t| {
            if t.xong == 1 {
                dung.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!((kq.da_ghi.len(), kq.loi.as_deref(), kq.xong_het), (1, Some(DA_DUNG), false));
        assert_eq!(*q.cap.borrow(), 1, "không xin lượt cho nhóm bị hủy");
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn xuat_nen_gui_tien_do_roi_ket_qua() {
        let g = goc_tam("nen");
        let lo = lo_mau(&g, &[(1, None), (2, None)]);
        let hs = ho_so(&g.join("ra"), ChiaFile::MoiLanNap);
        let dem = Arc::new(Mutex::new((0u32, Vec::<bool>::new())));
        let (d1, d2) = (dem.clone(), dem.clone());
        let n = xuat_nen(
            &lo,
            &hs,
            Arc::new(move || {
                d1.lock().unwrap().0 += 1;
                Ok(lan())
            }),
            Arc::new(move |_, ok| d2.lock().unwrap().1.push(ok)),
            Arc::new(|| {}),
        );
        let t = Instant::now();
        let mut tien_do = Vec::new();
        let kq = loop {
            match n.nhan.recv_timeout(Duration::from_secs(10)).expect("không có kết quả") {
                SuKienXuat::TienDo(t) => tien_do.push((t.xong, t.tong)),
                SuKienXuat::Xong(kq) => break kq,
            }
        };
        assert!(t.elapsed() < Duration::from_secs(10));
        tien_do.dedup();
        assert_eq!(tien_do, [(0, 2), (1, 2), (2, 2)]);
        assert!(kq.xong_het && kq.da_ghi.len() == 2);
        assert_eq!(dem.lock().unwrap().clone(), (2, vec![true, true]));
        // Còn nghi trắng chưa xác nhận: kết quả lỗi ngay, không xin lượt
        let mut lo2 = lo_mau(&goc_tam("nen2"), &[(1, None)]);
        lo2.trang[0].loai_may = LoaiMay::Trang;
        let n2 = xuat_nen(&lo2, &hs, Arc::new(|| panic!("không được xin lượt")), Arc::new(|_, _| {}), Arc::new(|| {}));
        let SuKienXuat::Xong(kq2) = n2.nhan.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!("phải là kết quả") };
        assert!(kq2.loi.is_some());
        let _ = std::fs::remove_dir_all(&g);
    }

    /// 500 trang JPEG (~300 KB mỗi trang) ghép ≤ 5 s.
    #[test]
    #[ignore = "đo tốc độ, chạy tay: cargo test --release do_toc_do_ghep_500_trang -- --ignored"]
    fn do_toc_do_ghep_500_trang() {
        let g = goc_tam("toc_do");
        let mut jpeg = sinh_jpeg(KieuTrang::ChuDam, 200, Mau::Mau, 90).unwrap();
        // Đệm vùng chú thích (COM) để đúng ~300 KB mà vẫn là JPEG hợp lệ
        let them = 300_000usize.saturating_sub(jpeg.len());
        let mut com = vec![0xff, 0xfe];
        com.extend(((them.min(65_000) + 2) as u16).to_be_bytes());
        com.extend(vec![b' '; them.min(65_000)]);
        for _ in 0..(them / 65_000) {
            jpeg.splice(2..2, com.clone());
        }
        let nhom = NhomFile {
            giu: (0..500)
                .map(|i| {
                    let p = g.join(ten_tep_trang(i + 1));
                    std::fs::write(&p, &jpeg).unwrap();
                    p
                })
                .collect(),
            thuoc: Vec::new(),
        };
        let t = Instant::now();
        let (_, tk) = ghi_pdf(&nhom, &g.join("ra"), "scan", 200, &AtomicBool::new(false)).unwrap();
        println!("500 trang ({} KB mỗi trang): {:?}, PDF {} MB", jpeg.len() / 1000, t.elapsed(), tk.so_byte / 1_000_000);
        assert!(t.elapsed() < Duration::from_secs(5));
        let _ = std::fs::remove_dir_all(&g);
    }
}
