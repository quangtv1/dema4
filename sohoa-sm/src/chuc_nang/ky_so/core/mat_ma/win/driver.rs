//! Nhận diện driver USB token đã cài (chỉ đọc registry, không cần quyền quản trị), để màn Ký số hướng dẫn
//! cài khi thiếu.
//!
//! - Bit4id Universal MW (token đời mới): khoá `HKLM\SOFTWARE\WOW6432Node\bit4id`, hoặc file
//!   `%ProgramFiles(x86)%\Bit4Id\Universal MW\uninst.exe`.
//! - VGCA TokenManager / SafeNet eToken (token đời cũ): CSP tên bắt đầu bằng `eToken` trong
//!   `HKLM\SOFTWARE\Microsoft\Cryptography\Defaults\Provider`, hoặc `System32\eTOKCSP.dll`.
//! - VNPT-CA Token Manager: CSP tên bắt đầu bằng `VNPT-CA` (`VNPT-CA Ace PKI Token CSP v1.0`, bản mới v2.0), hoặc
//!   `System32\vnptca_p11_v8.dll`.
//! - Viettel-CA Token Manager: CSP tên bắt đầu bằng `Viettel` (`Viettel Group CSP V6.0`, bản cũ V4.0).
//!
//! Tên CSP đổi theo phiên bản driver nên chỉ khớp tiền tố.
//!
//! Phiên bản lấy từ mục gỡ cài đặt của Windows (`DisplayVersion`). Việc thu thập dấu vết (`thu_thap`) tách khỏi
//! việc đánh giá (`danh_gia`, hàm thuần) để thử được không cần registry.

use std::path::PathBuf;

use super::ffi_registry::Khoa;

/// Trang tải phần mềm (driver USB Token, công cụ ký) của Ban Cơ yếu Chính phủ.
pub(crate) const DRIVER_DOWNLOAD_URL: &str = "https://ca.gov.vn/tai-phan-mem";
/// Trang tải VNPT-CA Token Manager.
pub(crate) const VNPT_DOWNLOAD_URL: &str = "https://vnpt-ca.vn/download-page";
/// Trang tải Viettel-CA Token Manager.
pub(crate) const VIETTEL_DOWNLOAD_URL: &str = "https://viettel-ca.vn/tai-ve/viettel-ca-download";

const KHOA_BIT4ID: &str = r"SOFTWARE\WOW6432Node\bit4id";
const KHOA_CSP: &str = r"SOFTWARE\Microsoft\Cryptography\Defaults\Provider";
const KHOA_GO_CAI_DAT: [&str; 2] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];
/// Dịch vụ "Smart Card" của Windows.
const DICH_VU_SCARD: &str = "SCardSvr";
/// Giá trị `Start` của dịch vụ bị tắt.
const DICH_VU_TAT: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DriverItem {
    pub id: &'static str,
    pub name: &'static str,
    /// Loại token dùng driver này.
    pub tokens: &'static str,
    pub installed: bool,
    pub version: Option<String>,
    /// Dấu hiệu tìm thấy (khoá registry / file), để hỗ trợ kỹ thuật đối chiếu.
    pub evidence: Option<String>,
    /// Trang tải driver.
    pub download_url: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DriverStatus {
    pub drivers: Vec<DriverItem>,
    /// Có ít nhất một driver token.
    pub any_installed: bool,
    /// Dịch vụ Smart Card của Windows bị tắt: token không làm việc được.
    pub smart_card_disabled: bool,
}

impl DriverStatus {
    /// Các trang tải driver, mỗi trang một lần, kèm tên nhà cung cấp: "Ban Cơ yếu: url; VNPT-CA: url; ...".
    pub(crate) fn noi_tai(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        for d in &self.drivers {
            let ten = match d.download_url {
                VNPT_DOWNLOAD_URL => "VNPT-CA",
                VIETTEL_DOWNLOAD_URL => "Viettel-CA",
                _ => "Ban Cơ yếu",
            };
            let muc = format!("{ten}: {}", d.download_url);
            if !out.contains(&muc) {
                out.push(muc);
            }
        }
        out.join("; ")
    }
}

/// Dấu vết thô thu từ máy.
#[derive(Debug, Clone, Default)]
pub(crate) struct DauVet {
    /// Có khoá registry của bit4id.
    pub bit4id_khoa: bool,
    /// Đường dẫn file gỡ cài đặt của bit4id nếu có.
    pub bit4id_tep: Option<String>,
    /// `(DisplayName, DisplayVersion)` của các chương trình đã cài.
    pub chuong_trinh: Vec<(String, Option<String>)>,
    /// Tên các CSP đã đăng ký.
    pub csp: Vec<String>,
    /// Đường dẫn `eTOKCSP.dll` nếu có.
    pub etoken_dll: Option<String>,
    /// Đường dẫn thư viện PKCS#11 của VNPT-CA (`vnptca_p11_v8.dll`) nếu có.
    pub vnpt_dll: Option<String>,
    /// Giá trị `Start` của dịch vụ Smart Card.
    pub scard_start: Option<u32>,
}

/// Đánh giá dấu vết: bit4id, VGCA TokenManager / SafeNet eToken, VNPT-CA, Viettel-CA đã cài chưa.
pub(crate) fn danh_gia(dv: &DauVet) -> DriverStatus {
    let tim = |hop: &dyn Fn(&str) -> bool| {
        dv.chuong_trinh
            .iter()
            .find(|(ten, _)| hop(ten))
            .map(|(ten, ban)| (ten.clone(), ban.clone()))
    };

    let bit4id_prog = tim(&|n| n.to_ascii_lowercase().starts_with("bit4id"));
    let bit4id_evidence = if dv.bit4id_khoa {
        Some(format!(r"HKLM\{KHOA_BIT4ID}"))
    } else {
        dv.bit4id_tep.clone()
    };
    let bit4id = DriverItem {
        id: "bit4id",
        name: "Bit4id Universal Middleware",
        tokens: "USB Token đời mới của Ban Cơ yếu (bit4id)",
        installed: bit4id_evidence.is_some() || bit4id_prog.is_some(),
        version: bit4id_prog.and_then(|(_, v)| v),
        evidence: bit4id_evidence,
        download_url: DRIVER_DOWNLOAD_URL,
    };

    let etoken_prog = tim(&|n| {
        let n = n.to_ascii_lowercase();
        n.contains("tokenmanager")
            || n.contains("token manager")
            || n.contains("safenet")
            || n.contains("vgca")
    });
    let etoken_evidence = dv
        .csp
        .iter()
        .find(|n| n.starts_with("eToken"))
        .map(|n| format!("CSP {n}"))
        .or_else(|| dv.etoken_dll.clone());
    let etoken = DriverItem {
        id: "etoken",
        name: "VGCA TokenManager (SafeNet eToken)",
        tokens: "USB Token đời cũ của Ban Cơ yếu (SafeNet eToken)",
        installed: etoken_evidence.is_some(),
        version: etoken_prog.and_then(|(_, v)| v),
        evidence: etoken_evidence,
        download_url: DRIVER_DOWNLOAD_URL,
    };

    let csp_tien_to = |tien_to: &str| {
        let tien_to = tien_to.to_ascii_lowercase();
        dv.csp
            .iter()
            .find(|n| n.to_ascii_lowercase().starts_with(&tien_to))
            .map(|n| format!("CSP {n}"))
    };

    let vnpt_evidence = csp_tien_to("VNPT-CA").or_else(|| dv.vnpt_dll.clone());
    let vnpt = DriverItem {
        id: "vnpt",
        name: "VNPT-CA Token Manager",
        tokens: "USB Token của VNPT-CA",
        installed: vnpt_evidence.is_some(),
        version: tim(&|n| n.to_ascii_lowercase().contains("vnpt-ca")).and_then(|(_, v)| v),
        evidence: vnpt_evidence,
        download_url: VNPT_DOWNLOAD_URL,
    };

    let viettel_evidence = csp_tien_to("Viettel");
    let viettel = DriverItem {
        id: "viettel",
        name: "Viettel-CA Token Manager",
        tokens: "USB Token của Viettel-CA",
        installed: viettel_evidence.is_some(),
        version: tim(&|n| n.to_ascii_lowercase().contains("viettel")).and_then(|(_, v)| v),
        evidence: viettel_evidence,
        download_url: VIETTEL_DOWNLOAD_URL,
    };

    let drivers = vec![bit4id, etoken, vnpt, viettel];
    DriverStatus {
        any_installed: drivers.iter().any(|d| d.installed),
        drivers,
        smart_card_disabled: dv.scard_start == Some(DICH_VU_TAT),
    }
}

fn env_path(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|base| PathBuf::from(base).join(rest))
}

fn tep_ton_tai(var: &str, rest: &str) -> Option<String> {
    env_path(var, rest)
        .filter(|p| p.is_file())
        .map(|p| p.display().to_string())
}

/// Thu dấu vết từ registry và hệ thống file của máy.
pub(crate) fn thu_thap() -> DauVet {
    let mut chuong_trinh = Vec::new();
    for goc in KHOA_GO_CAI_DAT {
        let Some(khoa) = Khoa::mo(goc) else {
            continue;
        };
        for ten in khoa.khoa_con() {
            let Some(app) = Khoa::mo(&format!(r"{goc}\{ten}")) else {
                continue;
            };
            if let Some(hien_thi) = app.chuoi("DisplayName") {
                chuong_trinh.push((hien_thi, app.chuoi("DisplayVersion")));
            }
        }
    }
    DauVet {
        bit4id_khoa: Khoa::mo(KHOA_BIT4ID).is_some(),
        bit4id_tep: tep_ton_tai("ProgramFiles(x86)", r"Bit4Id\Universal MW\uninst.exe"),
        chuong_trinh,
        csp: Khoa::mo(KHOA_CSP).map(|k| k.khoa_con()).unwrap_or_default(),
        etoken_dll: tep_ton_tai("WINDIR", r"System32\eTOKCSP.dll"),
        vnpt_dll: tep_ton_tai("WINDIR", r"System32\vnptca_p11_v8.dll"),
        scard_start: Khoa::mo(&format!(r"SYSTEM\CurrentControlSet\Services\{DICH_VU_SCARD}"))
            .and_then(|k| k.so("Start")),
    }
}

/// Trạng thái driver USB Token trên máy.
pub(crate) fn kiem_tra() -> DriverStatus {
    danh_gia(&thu_thap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn may_trong_chua_co_driver() {
        let s = danh_gia(&DauVet::default());
        assert!(!s.any_installed);
        assert!(!s.smart_card_disabled);
        assert_eq!(s.drivers.len(), 4);
        assert!(s.drivers.iter().all(|d| !d.installed && d.evidence.is_none()));
        assert_eq!(
            s.noi_tai(),
            format!("Ban Cơ yếu: {DRIVER_DOWNLOAD_URL}; VNPT-CA: {VNPT_DOWNLOAD_URL}; Viettel-CA: {VIETTEL_DOWNLOAD_URL}")
        );
    }

    #[test]
    fn nhan_bit4id_qua_khoa_registry_va_lay_phien_ban() {
        let dv = DauVet {
            bit4id_khoa: true,
            chuong_trinh: vec![
                ("Git".into(), Some("2.0".into())),
                ("Bit4id Universal Middleware".into(), Some("1.2.3".into())),
            ],
            ..DauVet::default()
        };
        let s = danh_gia(&dv);
        let b = &s.drivers[0];
        assert!(b.installed && s.any_installed);
        assert_eq!(b.version.as_deref(), Some("1.2.3"));
        assert_eq!(
            b.evidence.as_deref(),
            Some(r"HKLM\SOFTWARE\WOW6432Node\bit4id")
        );
        assert!(!s.drivers[1].installed);
    }

    #[test]
    fn nhan_bit4id_chi_qua_chuong_trinh_da_cai() {
        let dv = DauVet {
            chuong_trinh: vec![("bit4id Universal MW".into(), None)],
            ..DauVet::default()
        };
        let s = danh_gia(&dv);
        assert!(s.drivers[0].installed);
        assert!(s.drivers[0].evidence.is_none());
    }

    #[test]
    fn nhan_etoken_qua_csp_hoac_dll_chu_khong_qua_ten_chuong_trinh() {
        let chi_ten = DauVet {
            chuong_trinh: vec![("VGCA TokenManager".into(), Some("9".into()))],
            ..DauVet::default()
        };
        assert!(!danh_gia(&chi_ten).drivers[1].installed);

        let qua_csp = DauVet {
            csp: vec!["Microsoft Base".into(), "eToken Base Cryptographic Provider".into()],
            chuong_trinh: vec![("SafeNet Authentication Client".into(), Some("10.8".into()))],
            ..DauVet::default()
        };
        let e = &danh_gia(&qua_csp).drivers[1];
        assert!(e.installed);
        assert_eq!(e.version.as_deref(), Some("10.8"));
        assert_eq!(e.evidence.as_deref(), Some("CSP eToken Base Cryptographic Provider"));

        let qua_dll = DauVet {
            etoken_dll: Some(r"C:\Windows\System32\eTOKCSP.dll".into()),
            ..DauVet::default()
        };
        assert!(danh_gia(&qua_dll).drivers[1].installed);
    }

    #[test]
    fn nhan_vnpt_va_viettel_qua_tien_to_csp_khong_phan_biet_phien_ban() {
        let dv = DauVet {
            csp: vec![
                "VNPT-CA Ace PKI Token CSP v2.0".into(),
                "Viettel Group CSP V6.0".into(),
            ],
            chuong_trinh: vec![
                ("VNPT-CA Token Manager".into(), Some("8.0".into())),
                ("Viettel Token Manager V6.0".into(), Some("6.0".into())),
            ],
            ..DauVet::default()
        };
        let s = danh_gia(&dv);
        let (vnpt, viettel) = (&s.drivers[2], &s.drivers[3]);
        assert!(vnpt.installed && viettel.installed && s.any_installed);
        assert_eq!(vnpt.version.as_deref(), Some("8.0"));
        assert_eq!(viettel.version.as_deref(), Some("6.0"));
        assert_eq!(viettel.evidence.as_deref(), Some("CSP Viettel Group CSP V6.0"));
        assert!(!s.drivers[0].installed && !s.drivers[1].installed);

        let chi_dll = DauVet {
            vnpt_dll: Some(r"C:\Windows\System32\vnptca_p11_v8.dll".into()),
            ..DauVet::default()
        };
        assert!(danh_gia(&chi_dll).drivers[2].installed);

        // Chỉ có tên chương trình, chưa đăng ký CSP: chưa coi là cài xong.
        let chi_ten = DauVet {
            chuong_trinh: vec![("Viettel Token Manager V6.0".into(), None)],
            ..DauVet::default()
        };
        assert!(!danh_gia(&chi_ten).drivers[3].installed);
    }

    #[test]
    fn dich_vu_smart_card_bi_tat_chi_khi_start_la_4() {
        for (start, tat) in [(Some(4), true), (Some(3), false), (Some(2), false), (None, false)] {
            let dv = DauVet {
                scard_start: start,
                ..DauVet::default()
            };
            assert_eq!(danh_gia(&dv).smart_card_disabled, tat, "{start:?}");
        }
    }

    #[test]
    fn thu_thap_tren_may_that_khong_loi() {
        // Chỉ đọc registry: không được panic dù máy không có token.
        let s = kiem_tra();
        assert_eq!(s.drivers.len(), 4);
    }
}
