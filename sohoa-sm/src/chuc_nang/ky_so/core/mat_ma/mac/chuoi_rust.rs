//! Kiểm chuỗi chứng thư bằng Rust thuần (macOS): từ chứng thư lá, qua CA trung gian (trong chữ ký hoặc ghim),
//! tới gốc đã ghim (Root G1 / G2 của Ban Cơ yếu, Root CA quốc gia). Không dùng kho chứng thư của hệ điều hành: chỉ tin gốc nhúng trong ứng dụng.
//!
//! Phần logic không phụ thuộc hệ điều hành nên các hàm thuần không gắn `cfg`; chỉ `mod mac` ở cấp trên gắn.

use std::sync::OnceLock;

use x509_cert::ext::pkix::{BasicConstraints, KeyUsage, KeyUsages};

use crate::chuc_nang::ky_so::core::loi_ky::Result;
use crate::chuc_nang::ky_so::core::mat_ma::chuoi::{ChainCheck, Revocation};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::ltv::{self, Fetched, RevStatus};
use crate::chuc_nang::ky_so::core::mat_ma::tin_cay::PINNED_CAS;

/// Số cấp tối đa của một chuỗi (chặn vòng lặp và chuỗi bất thường).
const MAX_DEPTH: usize = 8;

/// Một chứng thư CA đã ghim dùng làm điểm dựng chuỗi.
#[derive(Debug, Clone)]
pub(crate) struct CaGhim {
    pub cert: Cert,
    /// "Root G1" / "Root G2" nếu là gốc tin cậy; `None` với CA trung gian (chỉ giúp dựng chuỗi).
    pub goc: Option<&'static str>,
}

fn ca_ghim() -> &'static [CaGhim] {
    static CAS: OnceLock<Vec<CaGhim>> = OnceLock::new();
    CAS.get_or_init(|| {
        PINNED_CAS
            .iter()
            .filter_map(|ca| {
                let cert = Cert::from_der(&ca.verified_der().ok()?).ok()?;
                let goc = ca.role().la_goc().then(|| ca.role().label());
                Some(CaGhim { cert, goc })
            })
            .collect()
    })
}

/// Kiểm chuỗi của `cert` tại thời điểm `at` (None = bây giờ) với bộ gốc đã ghim của ứng dụng.
pub(crate) fn validate(
    cert: &Cert,
    extra: &[Cert],
    at: Option<i64>,
    check_revocation: bool,
) -> Result<ChainCheck> {
    Ok(validate_with(
        cert,
        extra,
        at,
        check_revocation,
        ca_ghim(),
        &|c, i| ltv::fetch(c, i),
    ))
}

/// Là CA được phép cấp chứng thư: `basicConstraints cA` và (nếu có `keyUsage`) `keyCertSign`.
pub(super) fn la_ca(cert: &Cert) -> bool {
    let tbs = cert.parsed().tbs_certificate();
    let ca = matches!(
        tbs.get_extension::<BasicConstraints>(),
        Ok(Some((_, bc))) if bc.ca
    );
    let ku = match tbs.get_extension::<KeyUsage>() {
        Ok(Some((_, ku))) => ku.0.contains(KeyUsages::KeyCertSign),
        Ok(None) => true,
        Err(_) => false,
    };
    ca && ku
}

fn giong(a: &Cert, b: &Cert) -> bool {
    a.der() == b.der()
}

/// Dựng chuỗi và kiểm. `goc_ghim`: bộ chứng thư ghim; `fetch`: lấy dữ liệu thu hồi (tách ra để thử không cần mạng).
pub(crate) fn validate_with(
    cert: &Cert,
    extra: &[Cert],
    at: Option<i64>,
    check_revocation: bool,
    goc_ghim: &[CaGhim],
    fetch: &dyn Fn(&Cert, &Cert) -> Result<Fetched>,
) -> ChainCheck {
    let at_unix = at.unwrap_or_else(now_unix);
    let mut elements = vec![cert.clone()];
    let mut problems = Vec::new();
    let mut self_signed_end = false;

    while elements.len() < MAX_DEPTH {
        let Some(current) = elements.last().cloned() else {
            break;
        };
        if current.is_self_issued() {
            self_signed_end = ltv::issued_and_signed_by(&current, &current);
            if !self_signed_end {
                problems.push("Chữ ký tự ký của chứng thư gốc không đúng.".to_owned());
            }
            break;
        }
        // CA ghim trước, rồi tới chứng thư kèm trong chữ ký.
        let issuer = goc_ghim
            .iter()
            .map(|g| &g.cert)
            .chain(extra.iter())
            .find(|c| {
                la_ca(c)
                    && !elements.iter().any(|e| giong(e, c))
                    && ltv::issued_and_signed_by(&current, c)
            })
            .cloned();
        match issuer {
            Some(c) => elements.push(c),
            None => {
                problems.push(format!(
                    "Không tìm thấy CA cấp chứng thư \"{}\" (thiếu CA trung gian hoặc chữ ký CA sai).",
                    current.common_name()
                ));
                break;
            }
        }
    }
    if elements.len() >= MAX_DEPTH {
        problems.push("Chuỗi chứng thư quá dài.".to_owned());
    }

    let goc = elements
        .last()
        .filter(|_| self_signed_end)
        .and_then(|last| {
            goc_ghim
                .iter()
                .find(|g| giong(&g.cert, last))
                .and_then(|g| g.goc)
        });
    let trusted = goc.is_some();
    if self_signed_end && !trusted {
        problems.push(crate::chuc_nang::ky_so::core::mat_ma::chuoi::KHONG_VE_GOC.to_owned());
    }

    let time_valid = elements.iter().all(|c| c.is_valid_at(at_unix));
    if !time_valid {
        problems.push("Có chứng thư trong chuỗi hết hạn hoặc chưa có hiệu lực tại thời điểm kiểm.".to_owned());
    }

    let (revocation, revoked_at) = if check_revocation && trusted {
        kiem_thu_hoi(&elements, fetch)
    } else {
        (Revocation::NotChecked, None)
    };

    ChainCheck {
        trusted,
        root: goc,
        time_valid,
        revocation,
        revoked_at,
        elements,
        problems,
    }
}

/// Thu hồi của mọi chứng thư trừ gốc. Có chứng thư bị thu hồi thì `Revoked`; không lấy được dữ liệu thì `Unknown`.
fn kiem_thu_hoi(
    elements: &[Cert],
    fetch: &dyn Fn(&Cert, &Cert) -> Result<Fetched>,
) -> (Revocation, Option<i64>) {
    let mut result = Revocation::Good;
    for pair in elements.windows(2) {
        match fetch(&pair[0], &pair[1]).map(|f| f.info().status) {
            Ok(RevStatus::Good) => {}
            Ok(RevStatus::Revoked(t)) => return (Revocation::Revoked, Some(t)),
            Ok(RevStatus::Unknown) | Err(_) => result = Revocation::Unknown,
        }
    }
    (result, None)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy};
    use crate::chuc_nang::ky_so::core::mat_ma::ltv::RevInfo;
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::{issue, key, TestPki};

    fn khong_mang(_: &Cert, _: &Cert) -> Result<Fetched> {
        Err(LoiKy::new(ErrorCode::RevocationUnknown, "không có mạng"))
    }

    fn goc(cert: &Cert) -> Vec<CaGhim> {
        vec![CaGhim { cert: cert.clone(), goc: Some("Root G2") }]
    }

    fn kiem(c: &Cert, extra: &[Cert], at: Option<i64>, ghim: &[CaGhim]) -> ChainCheck {
        validate_with(c, extra, at, false, ghim, &khong_mang)
    }

    fn fetched(status: RevStatus) -> Result<Fetched> {
        Ok(Fetched::Crl(
            Vec::new(),
            RevInfo { status, produced_at: 0, next_update: None },
        ))
    }

    #[test]
    fn chuoi_ve_goc_ghim_la_tin_cay() {
        let pki = TestPki::new();
        let r = kiem(&pki.signer, &[], None, &goc(&pki.ca));
        assert!(r.trusted && r.time_valid, "{:?}", r.problems);
        assert_eq!(r.root, Some("Root G2"));
        assert_eq!(r.elements.len(), 2);
        assert_eq!(r.revocation, Revocation::NotChecked);
    }

    #[test]
    fn goc_la_khong_ghim_thi_khong_tin_nhung_van_dung_chuoi() {
        let pki = TestPki::new();
        let r = kiem(&pki.signer, std::slice::from_ref(&pki.ca), None, &[]);
        assert!(!r.trusted);
        assert_eq!(r.root, None);
        assert_eq!(r.elements.len(), 2);
        assert!(!r.problems.is_empty());
    }

    #[test]
    fn la_het_han_tai_thoi_diem_kiem() {
        let pki = TestPki::new();
        let sau_hai_nam = now_unix() + 2 * 365 * 86_400;
        let r = kiem(&pki.signer, &[], Some(sau_hai_nam), &goc(&pki.ca));
        assert!(r.trusted);
        assert!(!r.time_valid);
        let truoc = now_unix() - 86_400 * 30;
        assert!(!kiem(&pki.signer, &[], Some(truoc), &goc(&pki.ca)).time_valid);
    }

    #[test]
    fn chu_ky_ca_sai_khong_tin() {
        let pki = TestPki::new();
        // CA giả trùng tên với CA thật nhưng khác khoá: lá không do nó ký.
        let gia = issue("CA thử", &key(9), None, true, None);
        let r = kiem(&pki.signer, &[], None, &goc(&gia));
        assert!(!r.trusted);
        assert_eq!(r.elements.len(), 1);
    }

    #[test]
    fn thieu_trung_gian_khong_tin() {
        let goc_key = key(11);
        let trung_key = key(12);
        let root = issue("Gốc thử", &goc_key, None, true, None);
        let trung = issue("Trung gian thử", &trung_key, Some((&root, &goc_key)), true, None);
        let la = issue("Lá thử", &key(13), Some((&trung, &trung_key)), false, None);
        let ghim = goc(&root);
        let day_du = kiem(&la, std::slice::from_ref(&trung), None, &ghim);
        assert!(day_du.trusted, "{:?}", day_du.problems);
        assert_eq!(day_du.elements.len(), 3);
        let thieu = kiem(&la, &[], None, &ghim);
        assert!(!thieu.trusted);
        assert_eq!(thieu.elements.len(), 1);
    }

    #[test]
    fn chuoi_vong_lap_dung_lai() {
        let (ka, kb) = (key(21), key(22));
        let a0 = issue("A", &ka, None, true, None);
        let b = issue("B", &kb, Some((&a0, &ka)), true, None);
        let a = issue("A", &ka, Some((&b, &kb)), true, None);
        let la = issue("Lá", &key(23), Some((&a0, &ka)), false, None);
        let r = kiem(&la, &[a, b], None, &[]);
        assert!(!r.trusted);
        assert_eq!(r.elements.len(), 3);
    }

    #[test]
    fn chung_thu_khong_phai_ca_khong_duoc_lam_cap_tren() {
        let pki = TestPki::new();
        let la2 = issue("Lá hai", &key(5), Some((&pki.signer, &pki.signer_key)), false, None);
        let r = kiem(&la2, &[pki.signer.clone(), pki.ca.clone()], None, &goc(&pki.ca));
        assert!(!r.trusted);
        assert_eq!(r.elements.len(), 1);
    }

    #[test]
    fn thu_hoi_theo_du_lieu_lay_duoc() {
        let pki = TestPki::new();
        let ghim = goc(&pki.ca);
        let chay = |f: &dyn Fn(&Cert, &Cert) -> Result<Fetched>| {
            validate_with(&pki.signer, &[], None, true, &ghim, f)
        };
        assert_eq!(chay(&|_, _| fetched(RevStatus::Good)).revocation, Revocation::Good);
        let r = chay(&|_, _| fetched(RevStatus::Revoked(1_790_000_000)));
        assert_eq!((r.revocation, r.revoked_at), (Revocation::Revoked, Some(1_790_000_000)));
        assert_eq!(chay(&khong_mang).revocation, Revocation::Unknown);
        assert_eq!(chay(&|_, _| fetched(RevStatus::Unknown)).revocation, Revocation::Unknown);
    }

    #[test]
    fn khong_kiem_thu_hoi_khi_chuoi_khong_tin() {
        let pki = TestPki::new();
        let r = validate_with(&pki.signer, &[], None, true, &[], &|_, _| fetched(RevStatus::Good));
        assert_eq!(r.revocation, Revocation::NotChecked);
    }

    #[test]
    fn bo_goc_ghim_that_nap_duoc() {
        let cas = ca_ghim();
        assert_eq!(cas.len(), PINNED_CAS.len());
        assert_eq!(cas.iter().filter(|c| c.goc.is_some()).count(), 11, "G1, G2 Ban Cơ yếu; quốc gia G2, 2×G3, USBTOKEN, RS, MOBILEPKI, TSA, EMA, MIC");
        // Mọi CA ghim đều tự dựng được chuỗi tới gốc ghim.
        for ca in cas.iter().filter(|c| c.goc.is_none()) {
            let r = validate_with(&ca.cert, &[], None, false, cas, &khong_mang);
            assert!(r.trusted, "{}: {:?}", ca.cert.common_name(), r.problems);
        }
    }

    /// Chứng thư TSA thật của Ban Cơ yếu: chuỗi qua CA trung gian ghim về Root G2, hiệu lực theo thời điểm hỏi.
    #[test]
    fn chung_thu_tsa_that_ve_root_g2_tin_cay() {
        let tsa = Cert::from_der(include_bytes!("../../../tests/fixtures/tsa-ban-co-yeu-02.cer")).unwrap();
        let (tu, den) = tsa.validity();
        let r = validate_with(&tsa, &[], Some(tu + 86_400), false, ca_ghim(), &khong_mang);
        assert!(r.trusted && r.time_valid, "{:?}", r.problems);
        assert_eq!(r.root, Some("Root G2"));
        assert!(r.elements.len() >= 2);
        // Ngoài thời hạn của chính chứng thư TSA: chuỗi vẫn về gốc nhưng không còn hiệu lực.
        let muon = validate_with(&tsa, &[], Some(den + 86_400), false, ca_ghim(), &khong_mang);
        assert!(muon.trusted && !muon.time_valid);
    }

    /// Qua `validate` công khai: dấu thời gian tài liệu của TSA Ban Cơ yếu được xác minh là tin cậy.
    #[test]
    fn xac_minh_dau_thoi_gian_tai_lieu_that_tin_cay() {
        use crate::chuc_nang::ky_so::core::kiem_tra::{Verdict, VerifyOptions, verify_pdf};
        let bytes = crate::chuc_nang::ky_so::core::pdf::fixture("verify/dau-thoi-gian-tai-lieu.pdf");
        let r = verify_pdf(&bytes, VerifyOptions::default()).unwrap();
        assert_eq!(r.signatures[1].verdict, Verdict::ValidTrusted, "{:?}", r.signatures[1].reason);
    }
}
