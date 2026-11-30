//! Giao thức app ↔ tiến trình con: con in mỗi sự kiện một dòng JSON ra stdout; app gửi `dung` qua stdin.

use super::may_quet::{LoiQuet, SuKienQuet};

/// Lệnh app gửi vào stdin của con để dừng nạp giấy.
pub const LENH_DUNG: &str = "dung";

/// Sự kiện → một dòng JSON (không có ký tự xuống dòng).
pub fn ma_hoa(sk: &SuKienQuet) -> String {
    serde_json::to_string(sk).unwrap_or_else(|_| {
        // Đường dẫn không phải UTF-8 hợp lệ: báo lỗi thay vì mất sự kiện
        serde_json::to_string(&SuKienQuet::Loi { loi: LoiQuet::Khac("không mã hoá được sự kiện".into()) }).unwrap_or_default()
    })
}

/// Một dòng stdout → sự kiện. Dòng trống, dòng rác của driver hoặc thiếu trường → `None`.
pub fn giai_ma(dong: &str) -> Option<SuKienQuet> {
    let dong = dong.trim();
    if !dong.starts_with('{') {
        return None;
    }
    serde_json::from_str(dong).ok()
}

/// Dòng stdin của con có phải lệnh dừng không.
pub fn la_lenh_dung(dong: &str) -> bool {
    dong.trim() == LENH_DUNG
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::may_quet::{MatTrang, ThietBi};
    use std::path::PathBuf;

    fn mau_sk() -> Vec<SuKienQuet> {
        vec![
            SuKienQuet::ThietBi { thiet_bi: ThietBi { ma: "twain:Canon DR-G1130".into(), ten: "Canon DR-G1130".into() } },
            SuKienQuet::Trang { duong_dan: PathBuf::from("/tmp/lô/p000001.jpg"), mat: MatTrang::Truoc, dpi: 300, rong: 2480, cao: 3508 },
            SuKienQuet::Trang { duong_dan: PathBuf::from("a b/p000002.jpg"), mat: MatTrang::Sau, dpi: 300, rong: 2480, cao: 3508 },
            SuKienQuet::CanhBao { chu: "Hai tờ dính".into() },
            SuKienQuet::Loi { loi: LoiQuet::NapChong },
            SuKienQuet::Loi { loi: LoiQuet::Khac("lỗi lạ".into()) },
            SuKienQuet::Xong,
        ]
    }

    #[test]
    fn moi_su_kien_di_het_vong() {
        for sk in mau_sk() {
            let dong = ma_hoa(&sk);
            assert!(!dong.contains('\n'));
            assert_eq!(giai_ma(&dong), Some(sk));
        }
    }

    #[test]
    fn duong_dan_tieng_viet_va_dau_cach_giu_nguyen() {
        let chuoi = "/Thư mục/Hồ sơ số 1/p000001.jpg";
        let sk = SuKienQuet::Trang { duong_dan: PathBuf::from(chuoi), mat: MatTrang::Truoc, dpi: 300, rong: 1, cao: 1 };
        let Some(SuKienQuet::Trang { duong_dan, .. }) = giai_ma(&ma_hoa(&sk)) else { panic!("không giải mã được") };
        assert_eq!(duong_dan.to_string_lossy(), chuoi);
    }

    #[test]
    fn dong_rac_hoac_thieu_truong_la_none() {
        for dong in ["", "   ", "Canon driver v1.2", "{", "{\"s\":\"trang\"}", "{\"s\":\"khong_co\"}", "[1,2]", "{\"s\":\"loi\"}"] {
            assert_eq!(giai_ma(dong), None, "{dong:?}");
        }
    }

    #[test]
    fn dong_co_khoang_trang_van_doc_duoc() {
        assert_eq!(giai_ma("  {\"s\":\"xong\"}\r\n"), Some(SuKienQuet::Xong));
    }

    #[test]
    fn lenh_dung() {
        assert!(la_lenh_dung("dung\n"));
        assert!(!la_lenh_dung("dungx"));
    }
}
