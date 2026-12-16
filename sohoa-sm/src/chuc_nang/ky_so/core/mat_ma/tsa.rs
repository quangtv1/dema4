//! Dấu thời gian RFC 3161 (port `TimestampClient.cs`).
//!
//! - `TimeStampReq` v1, messageImprint SHA-256 của giá trị chữ ký, nonce 64-bit từ bộ sinh ngẫu nhiên của hệ
//!   điều hành, `certReq = true`; POST `application/timestamp-query` tới `http://tsa.ca.gov.vn/`.
//! - Tối đa 8 yêu cầu đồng thời, thời hạn 180 giây; lỗi mạng thì thử lại một lần, TSA từ chối thì không.
//! - Kiểm phản hồi: PKIStatus, nonce, messageImprint, chữ ký của TSA, EKU `timeStamping` (module `verify`).
//!   Chuỗi chứng thư TSA tới Root G2 kiểm ở `chain`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use der::asn1::{Int, ObjectIdentifier, OctetString};
use der::{Decode, Encode};
use sha2_011::{Digest, Sha256};
use crate::chuc_nang::ky_so::core::hang_so::{oid, signing as k};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use x509_tsp::{MessageImprint, TimeStampReq, TimeStampResp, TspVersion, TstInfo};

use crate::chuc_nang::ky_so::core::mat_ma::xac_minh::{TimestampInfo, verify_timestamp_token};

fn fail(message: impl Into<String>) -> LoiKy {
    LoiKy::new(ErrorCode::TimestampInvalid, message)
}

/// Đèn hiệu đếm đơn giản giới hạn số yêu cầu đồng thời.
#[derive(Debug)]
struct Gate {
    free: Mutex<usize>,
    wake: Condvar,
}

impl Gate {
    fn enter(&self) -> GateTicket<'_> {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        while *free == 0 {
            free = self.wake.wait(free).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        GateTicket(self)
    }
}

struct GateTicket<'a>(&'a Gate);

impl Drop for GateTicket<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.0.wake.notify_one();
    }
}

/// Số đo thời gian của một loại lệnh trong lô: số lần, tổng và lần lâu nhất (mili giây).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoDo {
    pub lan: u64,
    pub tong_ms: u64,
    pub max_ms: u64,
}

impl SoDo {
    pub fn trung_binh_ms(&self) -> u64 {
        self.tong_ms.checked_div(self.lan).unwrap_or(0)
    }
}

/// Bộ đếm thời gian dùng chung giữa các luồng ký.
#[derive(Debug, Default)]
pub struct DemGio {
    lan: AtomicU64,
    tong_us: AtomicU64,
    max_us: AtomicU64,
}

impl DemGio {
    pub fn ghi(&self, t: Duration) {
        let us = u64::try_from(t.as_micros()).unwrap_or(u64::MAX);
        self.lan.fetch_add(1, Ordering::Relaxed);
        self.tong_us.fetch_add(us, Ordering::Relaxed);
        self.max_us.fetch_max(us, Ordering::Relaxed);
    }

    pub fn doc(&self) -> SoDo {
        SoDo {
            lan: self.lan.load(Ordering::Relaxed),
            tong_ms: self.tong_us.load(Ordering::Relaxed) / 1000,
            max_ms: self.max_us.load(Ordering::Relaxed) / 1000,
        }
    }
}

/// Máy khách TSA dùng chung cho cả lô ký.
#[derive(Debug)]
pub struct TsaClient {
    url: String,
    timeout: Duration,
    gate: Gate,
    /// Thời gian từng vòng lấy dấu thời gian cho chữ ký (gồm cả lần thử lại, không gồm lúc chờ tới lượt).
    dem: DemGio,
    thu_lai: AtomicU64,
}

/// Token kèm thông tin đã kiểm.
#[derive(Debug, Clone)]
pub struct Timestamp {
    pub token_der: Vec<u8>,
    pub info: TimestampInfo,
}

impl Default for TsaClient {
    fn default() -> Self {
        Self::new(k::TSA_URL)
    }
}

impl TsaClient {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            timeout: Duration::from_secs(k::TSA_TIMEOUT_SECONDS),
            gate: Gate {
                free: Mutex::new(k::MAX_TSA_CONCURRENCY),
                wake: Condvar::new(),
            },
            dem: DemGio::default(),
            thu_lai: AtomicU64::new(0),
        }
    }

    /// Số đo các vòng lấy dấu thời gian đã gọi qua máy khách này và số lần phải thử lại vì lỗi mạng.
    pub fn so_do(&self) -> (SoDo, u64) {
        (self.dem.doc(), self.thu_lai.load(Ordering::Relaxed))
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Lấy dấu thời gian cho giá trị chữ ký `signature`.
    pub fn timestamp(&self, signature: &[u8]) -> Result<Timestamp> {
        self.request(signature, self.timeout, true)
    }

    /// Giờ của máy chủ TSA: `genTime` (giây Unix) của một token trên dữ liệu ngẫu nhiên, đã kiểm như token
    /// thật (nonce, imprint, chữ ký của TSA). Thời hạn `timeout`, không thử lại để mất mạng thì biết sớm.
    pub fn server_time(&self, timeout: Duration) -> Result<i64> {
        let mut data = [0u8; 32];
        getrandom03::fill(&mut data)
            .map_err(|e| fail(format!("Không sinh được số ngẫu nhiên: {e}")))?;
        Ok(self.request(&data, timeout, false)?.info.gen_time)
    }

    fn request(&self, signature: &[u8], timeout: Duration, retry: bool) -> Result<Timestamp> {
        let imprint: [u8; 32] = Sha256::digest(signature).into();
        let nonce = random_nonce()?;
        let request = TimeStampReq {
            version: TspVersion::V1,
            message_imprint: MessageImprint {
                hash_algorithm: spki::AlgorithmIdentifier {
                    oid: ObjectIdentifier::new(oid::SHA256).map_err(|e| fail(e.to_string()))?,
                    parameters: None,
                },
                hashed_message: OctetString::new(imprint.as_slice())
                    .map_err(|e| fail(e.to_string()))?,
            },
            req_policy: None,
            nonce: Some(nonce.clone()),
            cert_req: true,
            extensions: None,
        };
        let body = request
            .to_der()
            .map_err(|e| fail(format!("Không dựng được yêu cầu dấu thời gian: {e}")))?;

        let reply = {
            let _ticket = self.gate.enter();
            let tu = Instant::now();
            let lan_dau = self.post(&body, timeout);
            if retry && matches!(lan_dau, Err(Transport::Network(_))) {
                self.thu_lai.fetch_add(1, Ordering::Relaxed);
            }
            let kq = match lan_dau {
                Err(Transport::Network(first)) if retry => self.post(&body, timeout).map_err(|e| match e {
                    Transport::Network(second) => Transport::Network(format!("(đã thử 2 lần): {second}. Lần đầu: {first}")),
                    khac => khac,
                }),
                khac => khac,
            };
            // Chỉ đo các vòng cho chữ ký; lần hỏi giờ đầu lô không tính
            if retry {
                self.dem.ghi(tu.elapsed());
            }
            match kq {
                Err(Transport::Network(m)) => {
                    let noi = if m.starts_with("(đã thử") { " " } else { ": " };
                    return Err(fail(format!("Không kết nối được máy chủ dấu thời gian {}{noi}{m}", self.url)));
                }
                Err(Transport::Rejected(m)) => return Err(fail(m)),
                Ok(bytes) => bytes,
            }
        };
        let token_der = check_reply(&reply, &imprint, &nonce)?;
        let info = verify_timestamp_token(&token_der, signature)?;
        Ok(Timestamp { token_der, info })
    }

    fn post(&self, body: &[u8], timeout: Duration) -> std::result::Result<Vec<u8>, Transport> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .post(&self.url)
            .header("Content-Type", k::TSA_CONTENT_TYPE)
            .send(body)
            .map_err(|e| Transport::Network(e.to_string()))?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(Transport::Rejected(format!(
                "Máy chủ dấu thời gian trả về HTTP {status}. Không lấy được dấu thời gian."
            )));
        }
        response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_vec()
            .map_err(|e| Transport::Network(e.to_string()))
    }
}

enum Transport {
    /// Lỗi mạng: được thử lại.
    Network(String),
    /// Máy chủ trả lời nhưng từ chối: không thử lại.
    Rejected(String),
}

fn random_nonce() -> Result<Int> {
    let mut bytes = [0u8; k::TSA_NONCE_BYTES];
    getrandom03::fill(&mut bytes).map_err(|e| fail(format!("Không sinh được số ngẫu nhiên: {e}")))?;
    // Số dương, không có byte 0 thừa ở đầu.
    bytes[0] = (bytes[0] & 0x7F) | 0x40;
    Int::new(&bytes).map_err(|e| fail(e.to_string()))
}

/// Kiểm PKIStatus, imprint và nonce; trả về DER của TimeStampToken.
fn check_reply(reply: &[u8], imprint: &[u8; 32], nonce: &Int) -> Result<Vec<u8>> {
    let response = TimeStampResp::from_der(reply).map_err(|e| {
        fail(format!(
            "Phản hồi của máy chủ dấu thời gian không đọc được: {e}"
        ))
    })?;
    let status = response.status.status as u8;
    // 0 granted, 1 grantedWithMods.
    if status > 1 {
        let text = response
            .status
            .status_string
            .as_ref()
            .map(|s| format!("{s:?}"))
            .unwrap_or_default();
        return Err(fail(format!(
            "Máy chủ dấu thời gian từ chối (PKIStatus = {status}) {text}"
        )));
    }
    let token = response
        .time_stamp_token
        .ok_or_else(|| fail("Phản hồi của máy chủ dấu thời gian không có token."))?;
    let token_der = token.to_der().map_err(|e| fail(e.to_string()))?;
    let sd = crate::chuc_nang::ky_so::core::mat_ma::xac_minh::parse_signed_data(&token_der).map_err(|e| fail(e.message))?;
    let econtent = sd
        .encap_content_info
        .econtent
        .as_ref()
        .ok_or_else(|| fail("Token dấu thời gian không có TSTInfo."))?;
    let octets: OctetString = econtent
        .decode_as()
        .map_err(|e: der::Error| fail(e.to_string()))?;
    let tst = TstInfo::from_der(octets.as_bytes()).map_err(|e| fail(e.to_string()))?;
    if tst.message_imprint.hashed_message.as_bytes() != imprint {
        return Err(fail(
            "Dấu thời gian trả về không khớp yêu cầu (messageImprint).",
        ));
    }
    if tst.nonce.as_ref() != Some(nonce) {
        return Err(fail("Dấu thời gian trả về không khớp yêu cầu (nonce)."));
    }
    Ok(token_der)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonce_is_positive_and_random() {
        let a = random_nonce().unwrap();
        let b = random_nonce().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.as_bytes().len(), k::TSA_NONCE_BYTES);
        assert!(a.as_bytes()[0] & 0x80 == 0);
    }

    #[test]
    fn gate_limits_concurrency() {
        let gate = std::sync::Arc::new(Gate {
            free: Mutex::new(2),
            wake: Condvar::new(),
        });
        let active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let peak = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let threads: Vec<_> = (0..6)
            .map(|_| {
                let (gate, active, peak) = (gate.clone(), active.clone(), peak.clone());
                std::thread::spawn(move || {
                    let _t = gate.enter();
                    let now = active.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    peak.fetch_max(now, std::sync::atomic::Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(30));
                    active.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(peak.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[test]
    fn unreachable_server_is_reported_after_retry() {
        let client = TsaClient {
            url: "http://127.0.0.1:9/".into(),
            timeout: Duration::from_secs(3),
            gate: Gate {
                free: Mutex::new(1),
                wake: Condvar::new(),
            },
            dem: DemGio::default(),
            thu_lai: AtomicU64::new(0),
        };
        let err = client.timestamp(b"chu ky").unwrap_err();
        assert_eq!(err.code, ErrorCode::TimestampInvalid);
        assert!(err.message.contains("đã thử 2 lần"), "{}", err.message);
        let (so_do, thu_lai) = client.so_do();
        assert_eq!((so_do.lan, thu_lai), (1, 1), "vòng lỗi vẫn được đo, tính một lần thử lại");
        // Hỏi giờ: không thử lại.
        let err = client.server_time(Duration::from_secs(3)).unwrap_err();
        assert!(
            err.message.contains("Không kết nối được"),
            "{}",
            err.message
        );
        assert!(!err.message.contains("đã thử 2 lần"), "{}", err.message);
    }

    /// Máy chủ TSA giả chạy trong tiến trình: ký token bằng PKI thử, chỉ nghe ở 127.0.0.1.
    mod tsa_gia {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
        use cms::content_info::{CmsVersion, ContentInfo};
        use cms::signed_data::{
            CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo,
            SignerInfos,
        };
        use der::asn1::{Int, OctetString, SetOfVec};
        use der::{Any, Decode, Encode};
        use spki::AlgorithmIdentifierOwned;
        use x509_cert::attr::Attribute;
        use x509_tsp::{GeneralizedTimeNanos, TimeStampReq, TstInfo, TspVersion};

        use super::*;
        use crate::chuc_nang::ky_so::core::mat_ma::khoa::SigAlg;
        use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::{issue, key, TestPki};
        use crate::chuc_nang::ky_so::core::mat_ma::xac_minh::{
            OID_CONTENT_TYPE, OID_MESSAGE_DIGEST, OID_SIGNED_DATA,
        };
        use crate::chuc_nang::ky_so::core::nguon_khoa::SigningKey;
        use crate::chuc_nang::ky_so::core::mat_ma::khoa::software::SoftwareKey;

        /// Cách máy chủ giả trả lời.
        #[derive(Clone, Copy)]
        pub enum CachTraLoi {
            /// Cấp token đúng.
            Dung,
            /// Cấp token nhưng sai nonce.
            SaiNonce,
            /// Trả HTTP 500.
            Loi500,
            /// PKIStatus = rejection (2).
            TuChoi,
        }

        const OID_TST_INFO: &str = "1.2.840.113549.1.9.16.1.4";

        fn attribute(oid: &str, value: Any) -> Attribute {
            Attribute {
                oid: ObjectIdentifier::new(oid).unwrap(),
                values: SetOfVec::try_from(vec![value]).unwrap(),
            }
        }

        /// DER của `TimeStampResp` granted, token ký bằng chứng thư TSA thử (EKU timeStamping).
        fn dung_phan_hoi(req: &TimeStampReq, nonce_sai: bool) -> Vec<u8> {
            let pki = TestPki::new();
            let tsa_key = key(3);
            let tsa_cert = issue(
                "TSA thử",
                &tsa_key,
                Some((&pki.ca, &key(1))),
                false,
                Some(oid::EKU_TIME_STAMPING),
            );
            let khoa = SoftwareKey::from_parts_p256(tsa_cert.clone(), tsa_key);
            let nonce = if nonce_sai {
                Some(Int::new(&[0x11, 0x22, 0x33]).unwrap())
            } else {
                req.nonce.clone()
            };
            let tst = TstInfo {
                version: TspVersion::V1,
                policy: ObjectIdentifier::new("1.2.3.4.5").unwrap(),
                message_imprint: req.message_imprint.clone(),
                serial_number: Int::new(&[0x2A]).unwrap(),
                gen_time: GeneralizedTimeNanos::from_unix_duration(Duration::from_secs(
                    1_795_057_200,
                ))
                .unwrap(),
                accuracy: None,
                ordering: false,
                nonce,
                tsa: None,
                extensions: None,
            };
            let tst_der = tst.to_der().unwrap();
            let signed_attrs = SetOfVec::try_from(vec![
                attribute(
                    OID_CONTENT_TYPE,
                    Any::encode_from(&ObjectIdentifier::new(OID_TST_INFO).unwrap()).unwrap(),
                ),
                attribute(
                    OID_MESSAGE_DIGEST,
                    Any::encode_from(
                        &OctetString::new(Sha256::digest(&tst_der).as_slice()).unwrap(),
                    )
                    .unwrap(),
                ),
            ])
            .unwrap();
            let to_sign: [u8; 32] = Sha256::digest(signed_attrs.to_der().unwrap()).into();
            let signature = khoa.sign_digest(&to_sign).unwrap();
            let sha256 = AlgorithmIdentifierOwned {
                oid: ObjectIdentifier::new(oid::SHA256).unwrap(),
                parameters: None,
            };
            let tbs = tsa_cert.parsed().tbs_certificate();
            let info = SignerInfo {
                version: CmsVersion::V1,
                sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                    issuer: tbs.issuer().clone(),
                    serial_number: tbs.serial_number().clone(),
                }),
                digest_alg: sha256.clone(),
                signed_attrs: Some(signed_attrs),
                signature_algorithm: AlgorithmIdentifierOwned {
                    oid: ObjectIdentifier::new(SigAlg::EcdsaSha256.signature_oid()).unwrap(),
                    parameters: None,
                },
                signature: OctetString::new(signature).unwrap(),
                unsigned_attrs: None,
            };
            let sd = SignedData {
                version: CmsVersion::V3,
                digest_algorithms: SetOfVec::try_from(vec![sha256]).unwrap(),
                encap_content_info: EncapsulatedContentInfo {
                    econtent_type: ObjectIdentifier::new(OID_TST_INFO).unwrap(),
                    econtent: Some(Any::encode_from(&OctetString::new(tst_der).unwrap()).unwrap()),
                },
                certificates: Some(CertificateSet(
                    SetOfVec::try_from(vec![CertificateChoices::Certificate(
                        tsa_cert.parsed().clone(),
                    )])
                    .unwrap(),
                )),
                crls: None,
                signer_infos: SignerInfos(SetOfVec::try_from(vec![info]).unwrap()),
            };
            let token = ContentInfo {
                content_type: ObjectIdentifier::new(OID_SIGNED_DATA).unwrap(),
                content: Any::encode_from(&sd).unwrap(),
            }
            .to_der()
            .unwrap();
            // TimeStampResp ::= SEQUENCE { PKIStatusInfo { status 0 }, token }
            let mut body = vec![0x30, 0x03, 0x02, 0x01, 0x00];
            body.extend_from_slice(&token);
            let mut out = vec![0x30, 0x82, (body.len() >> 8) as u8, body.len() as u8];
            out.extend_from_slice(&body);
            out
        }

        /// Chạy một máy chủ nghe cổng ngẫu nhiên, phục vụ `so_lan` yêu cầu; trả về URL.
        pub fn chay(cach: CachTraLoi, so_lan: usize) -> String {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            std::thread::spawn(move || {
                for _ in 0..so_lan {
                    let Ok((mut stream, _)) = listener.accept() else {
                        return;
                    };
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let (head_end, len) = loop {
                        let n = stream.read(&mut chunk).unwrap_or(0);
                        if n == 0 {
                            break (0, 0);
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&buf[..pos]).to_lowercase();
                            let len = head
                                .lines()
                                .find_map(|l| l.strip_prefix("content-length:"))
                                .and_then(|v| v.trim().parse::<usize>().ok())
                                .unwrap_or(0);
                            break (pos + 4, len);
                        }
                    };
                    while buf.len() < head_end + len {
                        let n = stream.read(&mut chunk).unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    let (status, body) = match cach {
                        CachTraLoi::Loi500 => ("500 Internal Server Error", Vec::new()),
                        CachTraLoi::TuChoi => ("200 OK", vec![0x30, 0x05, 0x30, 0x03, 0x02, 0x01, 0x02]),
                        CachTraLoi::Dung | CachTraLoi::SaiNonce => {
                            let req = TimeStampReq::from_der(&buf[head_end..]).unwrap();
                            (
                                "200 OK",
                                dung_phan_hoi(&req, matches!(cach, CachTraLoi::SaiNonce)),
                            )
                        }
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/timestamp-reply\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&body);
                }
            });
            url
        }
    }

    /// Token từ TSA giả được kiểm đầy đủ (imprint, nonce, chữ ký, EKU) và trả về giờ máy chủ.
    #[test]
    fn mock_tsa_issues_verifiable_token() {
        let url = tsa_gia::chay(tsa_gia::CachTraLoi::Dung, 2);
        let client = TsaClient::new(&url);
        let stamp = client.timestamp(b"gia tri chu ky").unwrap();
        assert_eq!(stamp.info.gen_time, 1_795_057_200);
        assert_eq!(stamp.info.tsa.common_name(), "TSA thử");
        assert!(verify_timestamp_token(&stamp.token_der, b"gia tri chu ky").is_ok());
        assert!(verify_timestamp_token(&stamp.token_der, b"gia tri khac").is_err());
        let t = client.server_time(Duration::from_secs(5)).unwrap();
        assert_eq!(t, 1_795_057_200);
        // Chỉ vòng lấy dấu cho chữ ký được đo; lần hỏi giờ thì không
        let (so_do, thu_lai) = client.so_do();
        assert_eq!((so_do.lan, thu_lai), (1, 0));
        assert!(so_do.max_ms >= so_do.trung_binh_ms());
    }

    #[test]
    fn mock_tsa_wrong_nonce_is_rejected() {
        let url = tsa_gia::chay(tsa_gia::CachTraLoi::SaiNonce, 1);
        let err = TsaClient::new(&url).timestamp(b"chu ky").unwrap_err();
        assert_eq!(err.code, ErrorCode::TimestampInvalid);
        assert!(err.message.contains("nonce"), "{}", err.message);
    }

    #[test]
    fn mock_tsa_http_error_and_rejection_are_reported_without_retry() {
        let url = tsa_gia::chay(tsa_gia::CachTraLoi::Loi500, 1);
        let err = TsaClient::new(&url).timestamp(b"chu ky").unwrap_err();
        assert!(err.message.contains("HTTP 500"), "{}", err.message);
        let url = tsa_gia::chay(tsa_gia::CachTraLoi::TuChoi, 1);
        let err = TsaClient::new(&url).timestamp(b"chu ky").unwrap_err();
        assert!(err.message.contains("từ chối"), "{}", err.message);
    }

    /// Hỏi giờ TSA thật của Ban Cơ yếu (cần mạng): `cargo test --release -- --ignored real_tsa_time`.
    #[test]
    #[ignore]
    fn real_tsa_time_is_close_to_clock() {
        let t = TsaClient::default()
            .server_time(Duration::from_secs(15))
            .unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        println!("genTime {t}, máy {now}, lệch {}s", t - now);
        assert!((t - now).abs() < 24 * 3600);
    }

    /// Gọi TSA thật của Ban Cơ yếu (cần mạng): `cargo test --release -- --ignored real_tsa_issues`.
    #[test]
    #[ignore]
    fn real_tsa_issues_verifiable_token() {
        let client = TsaClient::default();
        let stamp = client.timestamp(b"gia tri chu ky thu").unwrap();
        println!(
            "TSA: {} | genTime {} | serial {} | policy {} | token {} byte",
            stamp.info.tsa.common_name(),
            stamp.info.gen_time,
            stamp.info.serial_hex,
            stamp.info.policy,
            stamp.token_der.len()
        );
        assert!(stamp.info.tsa.has_eku(oid::EKU_TIME_STAMPING));
        // Lưu chứng thư công khai của TSA làm fixture cho test chuỗi (đặt biến SMKS_SAVE_TSA_CERT=<đường dẫn>).
        if let Ok(path) = std::env::var("SMKS_SAVE_TSA_CERT") {
            std::fs::write(path, stamp.info.tsa.der()).unwrap();
        }
        // Token phủ đúng chữ ký đã gửi, không phủ chữ ký khác.
        assert!(verify_timestamp_token(&stamp.token_der, b"gia tri khac").is_err());
    }
}
