//! Backend TWAIN 2.x (Windows): máy trạng thái, FFI tới DSM, tiến trình con.
//!
//! Tiến trình con `dema4_saomai --quet-twain` là nơi duy nhất gọi DSM. DS (driver máy quét) mặc định giả định 64-bit,
//! cùng bit với app. Nếu DS của máy thật chỉ có bản 32-bit thì thêm một bin i686 nhỏ chỉ gọi `tien_trinh_con::chay`
//! và đổi `chuong_trinh_con` sang bin đó; máy trạng thái, giao thức, `MayQuetTwain` không đổi.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::giao_thuc;
use super::may_quet::{chay_gom_dong, CauHinhQuet, LenhCon, LoiQuet, MayQuet, SuKienQuet, ThietBi};

// TWAIN chỉ chạy trên Windows: các phần dưới là mã chỉ Windows dùng nên ngoài Windows không có chỗ gọi.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod tien_trinh_con;
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod dsm_windows;
#[cfg(test)]
pub(crate) mod dsm_gia;
#[cfg(all(test, windows))]
mod tests_ds_mau;
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod ffi;
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod may_trang_thai;

/// Đối số đầu tiên chọn chế độ TWAIN của binary.
pub const CO_QUET_TWAIN: &str = "--quet-twain";
/// Liệt kê máy thay vì quét.
pub const CO_LIET_KE: &str = "--liet-ke";
/// Mở thử một máy (mở DS rồi đóng) thay vì quét; theo sau là JSON `ThietBi`.
pub const CO_KIEM_TRA: &str = "--kiem-tra";
/// Chờ tối đa chừng này để con liệt kê xong máy.
const HAN_LIET_KE: Duration = Duration::from_secs(30);
/// Chờ tối đa chừng này để con mở thử xong một máy.
const HAN_KIEM_TRA: Duration = Duration::from_secs(30);

pub(crate) struct MayQuetTwain;

/// Chương trình chạy tiến trình con TWAIN. Một chỗ duy nhất để đổi sang bin 32-bit nếu cần.
fn chuong_trinh_con() -> Result<PathBuf, LoiQuet> {
    std::env::current_exe().map_err(|e| LoiQuet::Khac(format!("không tìm được chương trình quét: {e}")))
}

/// Các dòng stdout của lần liệt kê → danh sách máy. `Loi` của con → lỗi; kết thúc mà không có `Xong` → lỗi.
fn thiet_bi_tu_dong<'a>(dong: impl Iterator<Item = &'a str>) -> Result<Vec<ThietBi>, LoiQuet> {
    let mut ds = Vec::new();
    for d in dong {
        match giao_thuc::giai_ma(d) {
            Some(SuKienQuet::ThietBi { thiet_bi }) => ds.push(thiet_bi),
            Some(SuKienQuet::Loi { loi }) => return Err(loi),
            Some(SuKienQuet::Xong) => return Ok(ds),
            _ => {}
        }
    }
    Err(LoiQuet::MatKetNoi)
}

/// Chạy `lenh` (con in sự kiện `thiet_bi` rồi `xong`) và gom máy; quá `han` thì kill và báo `Treo`.
fn chay_liet_ke(lenh: Command, han: Duration) -> Result<Vec<ThietBi>, LoiQuet> {
    let dong = chay_gom_dong(lenh, han, |d| matches!(giao_thuc::giai_ma(d), Some(SuKienQuet::Xong | SuKienQuet::Loi { .. })))?;
    thiet_bi_tu_dong(dong.iter().map(String::as_str))
}

/// Các dòng stdout của lần mở thử: `xong` → ổn, `loi` → lỗi đó, con chết giữa chừng → mất kết nối.
fn ket_qua_tu_dong<'a>(dong: impl Iterator<Item = &'a str>) -> Result<(), LoiQuet> {
    for d in dong {
        match giao_thuc::giai_ma(d) {
            Some(SuKienQuet::Loi { loi }) => return Err(loi),
            Some(SuKienQuet::Xong) => return Ok(()),
            _ => {}
        }
    }
    Err(LoiQuet::MatKetNoi)
}

/// Chạy `lenh` (con mở thử máy rồi in `xong` hoặc `loi`); quá `han` thì kill và báo `Treo`.
fn chay_kiem_tra(lenh: Command, han: Duration) -> Result<(), LoiQuet> {
    let dong = chay_gom_dong(lenh, han, |d| matches!(giao_thuc::giai_ma(d), Some(SuKienQuet::Xong | SuKienQuet::Loi { .. })))?;
    ket_qua_tu_dong(dong.iter().map(String::as_str))
}

impl MayQuet for MayQuetTwain {
    fn kiem_tra_ket_noi(&self, tb: &ThietBi) -> Result<(), LoiQuet> {
        let json = serde_json::to_string(tb).map_err(|e| LoiQuet::Khac(e.to_string()))?;
        let mut lenh = Command::new(chuong_trinh_con()?);
        lenh.args([CO_QUET_TWAIN, CO_KIEM_TRA, &json]);
        chay_kiem_tra(lenh, HAN_KIEM_TRA)
    }

    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        let mut lenh = Command::new(chuong_trinh_con()?);
        lenh.args([CO_QUET_TWAIN, CO_LIET_KE]);
        chay_liet_ke(lenh, HAN_LIET_KE)
    }

    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        let ts = tien_trinh_con::ThamSoTwain { thiet_bi: tb.clone(), cau_hinh: ch.clone(), thu_muc: thu_muc.to_path_buf(), so_dau };
        let json = serde_json::to_string(&ts).map_err(|e| LoiQuet::Khac(e.to_string()))?;
        Ok(LenhCon { chuong_trinh: chuong_trinh_con()?, doi_so: vec![CO_QUET_TWAIN.into(), json], moi_truong: vec![] })
    }

    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        giao_thuc::giai_ma(dong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::may_quet::{Mat, Mau};

    fn ch() -> CauHinhQuet {
        CauHinhQuet { dpi: 300, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() }
    }

    #[test]
    fn lenh_con_mang_tham_so_json_va_giu_duong_dan_tieng_viet() {
        let tb = ThietBi { ma: "DR-G1130".into(), ten: "Canon DR-G1130".into() };
        let thu_muc = Path::new("/tmp/Tài liệu số/lô 1");
        let lenh = MayQuetTwain.lenh_con(&tb, &ch(), thu_muc, 7).unwrap();
        assert_eq!(lenh.doi_so[0], CO_QUET_TWAIN);
        let ts: tien_trinh_con::ThamSoTwain = serde_json::from_str(&lenh.doi_so[1]).unwrap();
        assert_eq!((ts.so_dau, ts.thu_muc.as_path(), ts.thiet_bi.ma.as_str()), (7, thu_muc, "DR-G1130"));
        assert_eq!(ts.cau_hinh, ch());
    }

    #[test]
    fn thiet_bi_tu_dong_gom_may_va_bao_loi() {
        let tb = SuKienQuet::ThietBi { thiet_bi: ThietBi { ma: "a".into(), ten: "A".into() } };
        let (tb_json, xong) = (giao_thuc::ma_hoa(&tb), giao_thuc::ma_hoa(&SuKienQuet::Xong));
        let ok = thiet_bi_tu_dong(["rác của driver", tb_json.as_str(), xong.as_str()].into_iter()).unwrap();
        assert_eq!(ok.len(), 1);
        let loi = giao_thuc::ma_hoa(&SuKienQuet::Loi { loi: LoiQuet::KhongCoDsm });
        assert_eq!(thiet_bi_tu_dong([loi.as_str()].into_iter()), Err(LoiQuet::KhongCoDsm));
        // Con chết giữa chừng, không có xong
        assert_eq!(thiet_bi_tu_dong([tb_json.as_str()].into_iter()), Err(LoiQuet::MatKetNoi));
    }

    #[test]
    fn ket_qua_tu_dong_xong_loi_va_con_chet() {
        let (xong, loi) = (giao_thuc::ma_hoa(&SuKienQuet::Xong), giao_thuc::ma_hoa(&SuKienQuet::Loi { loi: LoiQuet::KhongThayMay }));
        assert_eq!(ket_qua_tu_dong(["rác", xong.as_str()].into_iter()), Ok(()));
        assert_eq!(ket_qua_tu_dong([loi.as_str()].into_iter()), Err(LoiQuet::KhongThayMay));
        assert_eq!(ket_qua_tu_dong(["rác"].into_iter()), Err(LoiQuet::MatKetNoi));
    }

    #[cfg(unix)]
    #[test]
    fn chay_kiem_tra_doc_ket_qua_tu_tien_trinh_va_het_gio_thi_kill() {
        let chay = |cmd: &str, han| {
            let mut c = Command::new("sh");
            c.args(["-c", cmd]);
            chay_kiem_tra(c, han)
        };
        let xong = giao_thuc::ma_hoa(&SuKienQuet::Xong);
        let loi = giao_thuc::ma_hoa(&SuKienQuet::Loi { loi: LoiQuet::KetGiay });
        assert_eq!(chay(&format!("echo '{xong}'"), Duration::from_secs(10)), Ok(()));
        assert_eq!(chay(&format!("echo '{loi}'"), Duration::from_secs(10)), Err(LoiQuet::KetGiay));
        let t = std::time::Instant::now();
        assert_eq!(chay("sleep 30", Duration::from_millis(300)), Err(LoiQuet::Treo));
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn chay_liet_ke_doc_may_tu_tien_trinh_va_het_gio_thi_kill() {
        let tb = giao_thuc::ma_hoa(&SuKienQuet::ThietBi { thiet_bi: ThietBi { ma: "m".into(), ten: "Máy".into() } });
        let xong = giao_thuc::ma_hoa(&SuKienQuet::Xong);
        let mut c = Command::new("sh");
        c.args(["-c", &format!("echo '{tb}'; echo '{xong}'")]);
        let ds = chay_liet_ke(c, Duration::from_secs(10)).unwrap();
        assert_eq!(ds, vec![ThietBi { ma: "m".into(), ten: "Máy".into() }]);
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 30"]);
        let t = std::time::Instant::now();
        assert_eq!(chay_liet_ke(c, Duration::from_millis(300)), Err(LoiQuet::Treo));
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
