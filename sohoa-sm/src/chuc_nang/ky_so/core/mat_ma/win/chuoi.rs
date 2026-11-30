//! Dựng và kiểm chuỗi chứng thư tới Root G1 / Root G2 đã ghim bằng CryptoAPI của Windows, với **kho gốc độc
//! quyền** chỉ chứa hai gốc đã ghim: gốc khác người dùng cài vào Windows không làm chứng thư lạ thành "tin
//! cậy". CA trung gian đã ghim và các chứng thư đi kèm chữ ký được đưa vào làm kho phụ.
//!
//! Thu hồi (`CERT_CHAIN_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT`) chia ba: còn hiệu lực, đã thu hồi, không kiểm tra
//! được (mất mạng). Không kiểm được thì vẫn ký nhưng báo "chưa kiểm tra được thu hồi".

use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chuoi::{ChainCheck, Revocation};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::tin_cay::{CaRole, PINNED_CAS};

use super::ffi_chuoi as ffi;

const CERT_TRUST_IS_NOT_TIME_VALID: u32 = 0x1;
const CERT_TRUST_IS_NOT_TIME_NESTED: u32 = 0x2;
const CERT_TRUST_IS_REVOKED: u32 = 0x4;
const CERT_TRUST_IS_NOT_SIGNATURE_VALID: u32 = 0x8;
const CERT_TRUST_IS_NOT_VALID_FOR_USAGE: u32 = 0x10;
const CERT_TRUST_IS_UNTRUSTED_ROOT: u32 = 0x20;
const CERT_TRUST_REVOCATION_STATUS_UNKNOWN: u32 = 0x40;
const CERT_TRUST_IS_CYCLIC: u32 = 0x80;
const CERT_TRUST_IS_PARTIAL_CHAIN: u32 = 0x10000;
const CERT_TRUST_IS_OFFLINE_REVOCATION: u32 = 0x0100_0000;

/// Thời hạn tải CRL/OCSP khi kiểm thu hồi.
const REVOCATION_TIMEOUT_MS: u32 = 15_000;

fn pinned(role_filter: impl Fn(CaRole) -> bool) -> Vec<Vec<u8>> {
    PINNED_CAS
        .iter()
        .filter(|ca| role_filter(ca.role()))
        .filter_map(|ca| ca.verified_der().ok())
        .collect()
}

/// Kiểm chuỗi của `cert` tại thời điểm `at_unix` (None = bây giờ). `extra`: chứng thư kèm theo (ví dụ trong CMS).
pub(crate) fn validate(
    cert: &Cert,
    extra: &[Cert],
    at_unix: Option<i64>,
    check_revocation: bool,
) -> Result<ChainCheck> {
    let roots = pinned(|r| matches!(r, CaRole::RootG1 | CaRole::RootG2));
    let mut intermediates = pinned(|r| matches!(r, CaRole::SubCaG1 | CaRole::IntermediateG2));
    intermediates.extend(extra.iter().map(|c| c.der().to_vec()));
    let root_refs: Vec<&[u8]> = roots.iter().map(Vec::as_slice).collect();
    let extra_refs: Vec<&[u8]> = intermediates.iter().map(Vec::as_slice).collect();
    let raw = ffi::build(
        cert.der(),
        &root_refs,
        &extra_refs,
        at_unix,
        check_revocation,
        REVOCATION_TIMEOUT_MS,
    )
    .map_err(|m| LoiKy::new(ErrorCode::SignatureInvalid, m))?;
    let mut report = interpret(&raw.elements, raw.error_status, check_revocation);
    if report.revocation == Revocation::Revoked {
        report.revoked_at = raw.revoked_at;
    }
    Ok(report)
}

fn interpret(elements_der: &[Vec<u8>], status: u32, check_revocation: bool) -> ChainCheck {
    let elements: Vec<Cert> = elements_der
        .iter()
        .filter_map(|d| Cert::from_der(d).ok())
        .collect();
    let root = elements.last().and_then(|last| {
        PINNED_CAS
            .iter()
            .filter(|ca| matches!(ca.role(), CaRole::RootG1 | CaRole::RootG2))
            .find(|ca| ca.verified_der().is_ok_and(|der| der == last.der()))
            .map(|ca| ca.role().label())
    });
    let mut problems = Vec::new();
    if status & (CERT_TRUST_IS_UNTRUSTED_ROOT | CERT_TRUST_IS_PARTIAL_CHAIN) != 0 || root.is_none()
    {
        problems.push(
            "Chứng thư không thuộc CA Ban Cơ yếu (chuỗi không về Root G1 hoặc Root G2 đã ghim)."
                .to_owned(),
        );
    }
    if status & CERT_TRUST_IS_NOT_SIGNATURE_VALID != 0 {
        problems.push("Chữ ký trên một chứng thư trong chuỗi không hợp lệ.".to_owned());
    }
    if status & CERT_TRUST_IS_CYCLIC != 0 {
        problems.push("Chuỗi chứng thư bị vòng lặp.".to_owned());
    }
    let ignored = CERT_TRUST_IS_NOT_TIME_VALID
        | CERT_TRUST_IS_NOT_TIME_NESTED
        | CERT_TRUST_IS_REVOKED
        | CERT_TRUST_REVOCATION_STATUS_UNKNOWN
        | CERT_TRUST_IS_OFFLINE_REVOCATION
        | CERT_TRUST_IS_NOT_VALID_FOR_USAGE;
    let other = status
        & !ignored
        & !(CERT_TRUST_IS_UNTRUSTED_ROOT
            | CERT_TRUST_IS_PARTIAL_CHAIN
            | CERT_TRUST_IS_NOT_SIGNATURE_VALID
            | CERT_TRUST_IS_CYCLIC);
    if other != 0 {
        problems.push(format!(
            "Chuỗi chứng thư có lỗi (mã trạng thái 0x{other:08X})."
        ));
    }
    let time_valid = status & CERT_TRUST_IS_NOT_TIME_VALID == 0;
    if !time_valid {
        problems.push("Có chứng thư trong chuỗi hết hiệu lực ở thời điểm kiểm.".to_owned());
    }
    let revocation = if !check_revocation {
        Revocation::NotChecked
    } else if status & CERT_TRUST_IS_REVOKED != 0 {
        problems.push("Chứng thư số đã bị thu hồi.".to_owned());
        Revocation::Revoked
    } else if status & (CERT_TRUST_REVOCATION_STATUS_UNKNOWN | CERT_TRUST_IS_OFFLINE_REVOCATION)
        != 0
    {
        Revocation::Unknown
    } else {
        Revocation::Good
    };
    let trusted = root.is_some()
        && status
            & (CERT_TRUST_IS_UNTRUSTED_ROOT
                | CERT_TRUST_IS_PARTIAL_CHAIN
                | CERT_TRUST_IS_NOT_SIGNATURE_VALID
                | CERT_TRUST_IS_CYCLIC)
            == 0
        && other == 0;
    ChainCheck {
        trusted,
        root,
        time_valid,
        revocation,
        revoked_at: None,
        elements,
        problems,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::mat_ma::chuoi::{intermediates_for, is_trusted_signer};
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;

    /// Chứng thư "Máy chủ cấp dấu thời gian 02" lấy từ token thật (chứng thư công khai, không có khoá).
    const TSA_02: &[u8] = include_bytes!("../../../tests/fixtures/tsa-ban-co-yeu-02.cer");

    #[test]
    fn chung_thu_tsa_that_ve_root_g2() {
        let tsa = Cert::from_der(TSA_02).unwrap();
        // 01/01/2026: trong thời hạn của chứng thư TSA (03/06/2024 – 01/06/2034).
        let report = validate(&tsa, &[], Some(1_767_225_600), false).unwrap();
        assert!(report.trusted, "{:?}", report.problems);
        assert_eq!(report.root, Some("Root G2"));
        assert!(report.time_valid);
        assert_eq!(report.revocation, Revocation::NotChecked);
        assert_eq!(report.elements.len(), 2);
    }

    #[test]
    fn het_han_duoc_bao_nhung_chuoi_van_tin_cay() {
        let tsa = Cert::from_der(TSA_02).unwrap();
        // Năm 2040: chứng thư TSA đã hết hạn.
        let report = validate(&tsa, &[], Some(2_208_988_800), false).unwrap();
        assert!(report.trusted);
        assert!(!report.time_valid);
    }

    #[test]
    fn ca_thu_khong_tin_cay_du_duoc_kem_theo() {
        let pki = TestPki::new();
        let report = validate(&pki.signer, std::slice::from_ref(&pki.ca), None, false).unwrap();
        assert!(!report.trusted);
        assert!(report.root.is_none());
        assert!(!report.problems.is_empty());
        assert!(!is_trusted_signer(&pki.signer));
        assert!(intermediates_for(&pki.signer).is_empty());
    }

    #[test]
    fn dieu_phoi_chung_goi_duoc_kiem_chuoi_windows() {
        let tsa = Cert::from_der(TSA_02).unwrap();
        let report = crate::chuc_nang::ky_so::core::mat_ma::chuoi::kiem(
            &tsa,
            &[],
            Some(1_767_225_600),
            false,
        )
        .unwrap();
        assert!(report.trusted);
    }

    #[test]
    fn dien_giai_trang_thai_thu_hoi() {
        let tsa = Cert::from_der(TSA_02).unwrap();
        let der = vec![tsa.der().to_vec()];
        // Không kiểm thu hồi: luôn NotChecked.
        assert_eq!(
            interpret(&der, CERT_TRUST_IS_REVOKED, false).revocation,
            Revocation::NotChecked
        );
        assert_eq!(
            interpret(&der, CERT_TRUST_IS_REVOKED, true).revocation,
            Revocation::Revoked
        );
        assert_eq!(
            interpret(&der, CERT_TRUST_REVOCATION_STATUS_UNKNOWN, true).revocation,
            Revocation::Unknown
        );
        assert_eq!(
            interpret(&der, CERT_TRUST_IS_OFFLINE_REVOCATION, true).revocation,
            Revocation::Unknown
        );
        assert_eq!(interpret(&der, 0, true).revocation, Revocation::Good);
    }

    /// Kiểm thu hồi qua mạng với CA thật: `cargo test --release -- --ignored thu_hoi_voi_ca_that`.
    #[test]
    #[ignore = "cần mạng"]
    fn thu_hoi_voi_ca_that() {
        let tsa = Cert::from_der(TSA_02).unwrap();
        let report = validate(&tsa, &[], None, true).unwrap();
        println!(
            "thu hồi: {:?}; vấn đề: {:?}",
            report.revocation, report.problems
        );
        assert!(report.trusted);
        assert_ne!(report.revocation, Revocation::Revoked);
    }
}
