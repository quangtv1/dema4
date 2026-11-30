//! Tiến trình con TWAIN (`dema4_saomai --quet-twain`): đọc lệnh từ đối số, chạy máy trạng thái trên DSM,
//! in sự kiện từng dòng JSON ra stdout, nghe `dung` trên stdin. Không mở kho, license hay giao diện.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::may_trang_thai::{Dsm, PhienTwain};
use super::{CO_KIEM_TRA, CO_LIET_KE};
use crate::chuc_nang::scan_canon::core::giao_thuc;
use crate::chuc_nang::scan_canon::core::may_quet::{CauHinhQuet, LoiQuet, SuKienQuet, ThietBi};

/// Tham số một lần quét, app mẹ đưa qua đối số dưới dạng JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThamSoTwain {
    pub thiet_bi: ThietBi,
    pub cau_hinh: CauHinhQuet,
    pub thu_muc: PathBuf,
    pub so_dau: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lenh {
    LietKe,
    /// Mở thử DS của máy rồi đóng, không quét.
    KiemTra(ThietBi),
    Quet(ThamSoTwain),
}

/// Đối số sau `--quet-twain`: `--liet-ke`, `--kiem-tra <JSON ThietBi>`, hoặc một chuỗi JSON `ThamSoTwain`.
pub fn doc_lenh(args: &[String]) -> Result<Lenh, String> {
    match args {
        [a] if a == CO_LIET_KE => Ok(Lenh::LietKe),
        [a, json] if a == CO_KIEM_TRA => serde_json::from_str(json).map(Lenh::KiemTra).map_err(|e| format!("thiết bị kiểm tra không hợp lệ: {e}")),
        [json] => serde_json::from_str(json).map(Lenh::Quet).map_err(|e| format!("tham số quét không hợp lệ: {e}")),
        _ => Err("thiếu tham số quét".into()),
    }
}

/// Thư mục ghi tạm cho driver khi đường dẫn lô có ký tự ngoài ASCII: nơi cố định, ASCII, mọi người dùng ghi được.
pub fn thu_muc_tam() -> PathBuf {
    std::env::var_os("PUBLIC").map_or_else(std::env::temp_dir, PathBuf::from).join("dema4_scan_tmp")
}

fn chay_lenh<D: Dsm>(phien: &mut PhienTwain<D>, lenh: &Lenh, dung: &AtomicBool, gui: &mut dyn FnMut(SuKienQuet)) -> Result<(), LoiQuet> {
    phien.mo_dsm()?;
    match lenh {
        Lenh::LietKe => {
            for thiet_bi in phien.liet_ke()? {
                gui(SuKienQuet::ThietBi { thiet_bi });
            }
        }
        Lenh::KiemTra(tb) => {
            // Mở được DS là đủ chứng tỏ driver và máy trả lời; `dong` ở nơi gọi đóng DS rồi DSM
            phien.liet_ke()?;
            phien.mo_ds(tb)?;
        }
        Lenh::Quet(ts) => {
            // DSM chỉ mở được DS đã có trong danh sách của chính phiên này: liệt kê lại trước khi mở
            phien.liet_ke()?;
            phien.mo_ds(&ts.thiet_bi)?;
            let bao_cao = phien.dat_cap(&ts.cau_hinh)?;
            if !bao_cao.bo_qua.is_empty() {
                eprintln!("CAP driver không nhận: {:?}", bao_cao.bo_qua);
            }
            phien.quet(&ts.cau_hinh, &ts.thu_muc, ts.so_dau, dung, gui)?;
        }
    }
    Ok(())
}

/// Chạy một lệnh trên `dsm`; luôn đưa DSM về trạng thái 1 rồi in `xong` hoặc `loi`. Trả mã thoát (0 = xong).
pub fn chay_voi<D: Dsm>(dsm: D, lenh: &Lenh, ra: &mut dyn Write, dung: &AtomicBool, han_xfer: Duration, tam: PathBuf) -> i32 {
    let mut phien = PhienTwain::moi(dsm, tam).voi_han_xfer(han_xfer);
    let mut gui = |sk: SuKienQuet| {
        // Ống stdout đã đóng (app mẹ mất): ngừng nạp giấy
        if writeln!(ra, "{}", giao_thuc::ma_hoa(&sk)).and_then(|()| ra.flush()).is_err() {
            dung.store(true, Ordering::SeqCst);
        }
    };
    let ket_qua = chay_lenh(&mut phien, lenh, dung, &mut gui);
    phien.dong();
    match ket_qua {
        Ok(()) => {
            gui(SuKienQuet::Xong);
            0
        }
        Err(loi) => {
            gui(SuKienQuet::Loi { loi });
            1
        }
    }
}

/// Điểm vào từ `main`: `args` là các đối số sau `--quet-twain`. Trả mã thoát.
pub fn chay(args: &[String]) -> i32 {
    let lenh = match doc_lenh(args) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    chay_that(&lenh)
}

#[cfg(windows)]
fn chay_that(lenh: &Lenh) -> i32 {
    use std::io::BufRead;
    use std::sync::Arc;

    use super::dsm_windows::DsmWindows;
    use super::may_trang_thai::HAN_CHO_XFERREADY;

    let mut ra = std::io::stdout();
    let dung = Arc::new(AtomicBool::new(false));
    let dung_con = Arc::clone(&dung);
    std::thread::spawn(move || {
        for dong in std::io::stdin().lock().lines().map_while(Result::ok) {
            if giao_thuc::la_lenh_dung(&dong) {
                dung_con.store(true, Ordering::SeqCst);
                break;
            }
        }
    });
    match DsmWindows::moi() {
        Ok(dsm) => chay_voi(dsm, lenh, &mut ra, &dung, HAN_CHO_XFERREADY, thu_muc_tam()),
        Err(loi) => {
            let _ = writeln!(ra, "{}", giao_thuc::ma_hoa(&SuKienQuet::Loi { loi }));
            let _ = ra.flush();
            1
        }
    }
}

#[cfg(not(windows))]
fn chay_that(_lenh: &Lenh) -> i32 {
    let loi = SuKienQuet::Loi { loi: LoiQuet::Khac("Quét bằng TWAIN chỉ có trên Windows.".into()) };
    println!("{}", giao_thuc::ma_hoa(&loi));
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::may_quet::{Mat, Mau};
    use crate::chuc_nang::scan_canon::core::twain::dsm_gia::DsmGia;

    fn ts(thu_muc: &std::path::Path) -> ThamSoTwain {
        ThamSoTwain {
            thiet_bi: ThietBi { ma: "DR-G1130".into(), ten: "DR-G1130".into() },
            cau_hinh: CauHinhQuet { dpi: 300, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() },
            thu_muc: thu_muc.to_path_buf(),
            so_dau: 1,
        }
    }

    fn thu_muc_thu(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_con_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn chay(dsm: &mut DsmGia, lenh: &Lenh, dung: &AtomicBool, tam: &std::path::Path) -> (i32, Vec<SuKienQuet>) {
        let mut ra = Vec::new();
        let ma = chay_voi(dsm, lenh, &mut ra, dung, Duration::from_millis(300), tam.to_path_buf());
        (ma, String::from_utf8(ra).unwrap().lines().filter_map(giao_thuc::giai_ma).collect())
    }

    #[test]
    fn doc_lenh_nhan_liet_ke_json_va_tu_choi_rac() {
        assert_eq!(doc_lenh(&[CO_LIET_KE.into()]), Ok(Lenh::LietKe));
        let t = ts(std::path::Path::new("/x/Tài liệu"));
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(doc_lenh(&[json]), Ok(Lenh::Quet(t)));
        let may = ThietBi { ma: "m".into(), ten: "M".into() };
        assert_eq!(doc_lenh(&[CO_KIEM_TRA.into(), serde_json::to_string(&may).unwrap()]), Ok(Lenh::KiemTra(may)));
        assert!(doc_lenh(&[CO_KIEM_TRA.into(), "{hỏng".into()]).is_err());
        assert!(doc_lenh(&["{hỏng".into()]).is_err());
        assert!(doc_lenh(&[]).is_err());
    }

    #[test]
    fn kiem_tra_mo_ds_roi_dong_ds_roi_dong_dsm_theo_thu_tu() {
        use super::super::ffi::{DAT_IDENTITY, DAT_PARENT, MSG_CLOSEDS, MSG_CLOSEDSM, MSG_GETFIRST, MSG_OPENDS, MSG_OPENDSM};
        let d = thu_muc_thu("kiem_tra");
        let mut dsm = DsmGia::moi(1);
        let tb = ts(&d).thiet_bi;
        let (ma, sk) = chay(&mut dsm, &Lenh::KiemTra(tb.clone()), &AtomicBool::new(false), &d);
        assert_eq!((ma, sk.as_slice()), (0, [SuKienQuet::Xong].as_slice()));
        let thu_tu: Vec<_> = dsm.nhat_ky.iter().map(|&(dat, m, _)| (dat, m)).filter(|x| [(DAT_PARENT, MSG_OPENDSM), (DAT_IDENTITY, MSG_GETFIRST), (DAT_IDENTITY, MSG_OPENDS), (DAT_IDENTITY, MSG_CLOSEDS), (DAT_PARENT, MSG_CLOSEDSM)].contains(x)).collect();
        assert_eq!(thu_tu, [(DAT_PARENT, MSG_OPENDSM), (DAT_IDENTITY, MSG_GETFIRST), (DAT_IDENTITY, MSG_OPENDS), (DAT_IDENTITY, MSG_CLOSEDS), (DAT_PARENT, MSG_CLOSEDSM)]);
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
        // Máy không có trong danh sách: lỗi rõ ràng và vẫn về trạng thái 1
        let mut dsm = DsmGia::moi(1);
        let mut la = tb;
        la.ma = "May-Khac".into();
        let (ma, sk) = chay(&mut dsm, &Lenh::KiemTra(la), &AtomicBool::new(false), &d);
        assert_eq!((ma, sk.last()), (1, Some(&SuKienQuet::Loi { loi: LoiQuet::KhongThayMay })));
        assert_eq!(dsm.trang_thai, 1);
    }

    #[test]
    fn quet_in_trang_roi_xong_va_ve_trang_thai_1() {
        let d = thu_muc_thu("ok");
        let mut dsm = DsmGia::moi(4);
        let (ma, sk) = chay(&mut dsm, &Lenh::Quet(ts(&d)), &AtomicBool::new(false), &d);
        assert_eq!(ma, 0);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count(), 4);
        assert_eq!(sk.last(), Some(&SuKienQuet::Xong));
        assert!(d.join("p000004.jpg").exists());
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn quet_liet_ke_lai_truoc_khi_mo_ds_vi_dsm_that_chi_mo_ds_trong_danh_sach_phien_nay() {
        let d = thu_muc_thu("thu_tu_mo");
        let mut dsm = DsmGia::moi(1);
        let (ma, _) = chay(&mut dsm, &Lenh::Quet(ts(&d)), &AtomicBool::new(false), &d);
        assert_eq!(ma, 0);
        let vi_tri = |msg| dsm.nhat_ky.iter().position(|&(dat, m, _)| dat == super::super::ffi::DAT_IDENTITY && m == msg);
        let (lien_ke, mo) = (vi_tri(super::super::ffi::MSG_GETFIRST), vi_tri(super::super::ffi::MSG_OPENDS));
        assert!(lien_ke.is_some() && lien_ke < mo, "phải GETFIRST trước OPENDS: {:?}", dsm.nhat_ky);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nap_chong_giu_trang_truoc_va_bao_loi() {
        let d = thu_muc_thu("chong");
        let mut dsm = DsmGia::moi(6);
        dsm.loi_o_anh = Some((3, super::super::ffi::TWCC_PAPERDOUBLEFEED));
        let (ma, sk) = chay(&mut dsm, &Lenh::Quet(ts(&d)), &AtomicBool::new(false), &d);
        assert_eq!(ma, 1);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count(), 2);
        assert_eq!(sk.last(), Some(&SuKienQuet::Loi { loi: LoiQuet::NapChong }));
        assert_eq!((dsm.trang_thai, dsm.sai_thu_tu), (1, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn khong_thay_may_va_liet_ke() {
        let d = thu_muc_thu("may");
        let mut dsm = DsmGia::moi(1);
        let mut t = ts(&d);
        t.thiet_bi.ma = "May-Khac".into();
        let (ma, sk) = chay(&mut dsm, &Lenh::Quet(t), &AtomicBool::new(false), &d);
        assert_eq!((ma, sk.last()), (1, Some(&SuKienQuet::Loi { loi: LoiQuet::KhongThayMay })));
        assert_eq!(dsm.trang_thai, 1);

        let mut dsm = DsmGia::moi(0);
        dsm.may = vec!["A".into(), "B".into()];
        let (ma, sk) = chay(&mut dsm, &Lenh::LietKe, &AtomicBool::new(false), &d);
        assert_eq!(ma, 0);
        let ten: Vec<_> = sk.iter().filter_map(|s| if let SuKienQuet::ThietBi { thiet_bi } = s { Some(thiet_bi.ma.as_str()) } else { None }).collect();
        assert_eq!(ten, ["A", "B"]);
        assert_eq!(dsm.trang_thai, 1);
    }

    #[test]
    fn dung_truoc_khi_quet_chi_bao_xong() {
        let d = thu_muc_thu("dung");
        let mut dsm = DsmGia::moi(5);
        let (ma, sk) = chay(&mut dsm, &Lenh::Quet(ts(&d)), &AtomicBool::new(true), &d);
        assert_eq!((ma, sk.as_slice()), (0, [SuKienQuet::Xong].as_slice()));
        assert_eq!(dsm.trang_thai, 1);
    }
}
