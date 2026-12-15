//! Chứng thư CA tin cậy, nhúng trong binary và ghim bằng SHA-256: CA của Ban Cơ yếu Chính phủ và Root CA quốc gia
//! (NEAC), gốc của các CA công cộng như VNPT-CA, Viettel-CA.
//!
//! Bản .NET 1.4.0 đọc các file `.crt` cạnh file chạy (`SignatureVerifier.LoadPinnedCert`); thiếu
//! file nào thì mọi chữ ký thuộc nhánh đó bị coi là không tin cậy. Ở đây chứng thư được nhúng
//! lúc biên dịch nên không thể thiếu, và vẫn được kiểm tra lại với giá trị ghim trước khi dùng.
//!
//! Giá trị ghim là SHA-256 của chứng thư dạng DER, giống `GetCertHashString(SHA256)` của bản cũ.

use base64ct::{Base64, Encoding};
use sha2_011::{Digest, Sha256};
use crate::chuc_nang::ky_so::core::hang_so::ca;
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use x509_cert::Certificate;
use x509_cert::der::Decode;

const PEM_BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const PEM_END: &str = "-----END CERTIFICATE-----";

/// Giải mã khối `CERTIFICATE` đầu tiên trong văn bản PEM.
///
/// Cố ý dễ tính về cách xuống dòng: `cpg2.crt` của Ban Cơ yếu ngắt dòng Base64 ở 76 ký tự,
/// bộ đọc PEM chặt theo RFC 7468 (tối đa 64 ký tự) sẽ từ chối. Bản cũ dùng
/// `X509Certificate2.CreateFromPem` cũng chấp nhận dạng này. Tính toàn vẹn không dựa vào bước
/// này mà dựa vào phép so SHA-256 của DER với giá trị ghim.
fn decode_pem_certificate(pem: &[u8]) -> std::result::Result<Vec<u8>, String> {
    let text = std::str::from_utf8(pem).map_err(|_| "nội dung không phải văn bản".to_owned())?;
    let start = text.find(PEM_BEGIN).ok_or("thiếu dòng BEGIN CERTIFICATE")? + PEM_BEGIN.len();
    let length = text[start..]
        .find(PEM_END)
        .ok_or("thiếu dòng END CERTIFICATE")?;
    let body: String = text[start..start + length]
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    Base64::decode_vec(&body).map_err(|e| format!("Base64 không hợp lệ: {e}"))
}

/// Vai trò của một chứng thư CA trong chuỗi tin cậy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaRole {
    /// Gốc của nhánh G1.
    RootG1,
    /// CA cấp dưới của nhánh G1.
    SubCaG1,
    /// Gốc của nhánh G2, cũng là gốc của chuỗi TSA.
    RootG2,
    /// CA trung gian của nhánh G2.
    IntermediateG2,
    /// Vietnam National Root CA (G2): gốc của CA công cộng (VNPT-CA, Viettel-CA, FPT-CA...).
    RootQuocGia,
    /// Vietnam National Root CA - USBTOKEN.
    RootQuocGiaUsbToken,
    /// CA trung gian dưới Root CA quốc gia (chỉ giúp dựng chuỗi, không phải gốc).
    IntermediateQuocGia,
}

impl CaRole {
    /// Tên gọi hiển thị.
    pub const fn label(self) -> &'static str {
        match self {
            CaRole::RootG1 => "Root G1",
            CaRole::SubCaG1 => "Sub CA G1",
            CaRole::RootG2 => "Root G2",
            CaRole::IntermediateG2 => "CA trung gian G2",
            CaRole::RootQuocGia => "Root CA quốc gia",
            CaRole::RootQuocGiaUsbToken => "Root CA quốc gia USBTOKEN",
            CaRole::IntermediateQuocGia => "CA công cộng",
        }
    }

    /// Là gốc tin cậy (điểm neo của chuỗi), không phải CA trung gian.
    pub const fn la_goc(self) -> bool {
        matches!(
            self,
            CaRole::RootG1 | CaRole::RootG2 | CaRole::RootQuocGia | CaRole::RootQuocGiaUsbToken
        )
    }
}

/// Một chứng thư CA nhúng trong binary kèm giá trị ghim.
#[derive(Clone, Copy)]
pub struct PinnedCa {
    role: CaRole,
    file_name: &'static str,
    sha256_hex: &'static str,
    pem: &'static [u8],
}

impl std::fmt::Debug for PinnedCa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedCa")
            .field("role", &self.role)
            .field("file_name", &self.file_name)
            .field("sha256_hex", &self.sha256_hex)
            .finish_non_exhaustive()
    }
}

/// Chứng thư CA được ghim: năm của Ban Cơ yếu (theo `SignatureConstants.cs` của bản cũ), rồi Root CA quốc gia, rồi
/// CA trung gian của các tổ chức cung cấp dịch vụ chứng thực công cộng (VNPT-CA, Viettel-CA, FPT, BKAV, MISA…).
///
/// CA trung gian công cộng tải từ rootca.gov.vn, mỗi chứng thư đã kiểm chữ ký là do Root CA quốc gia G2 / USBTOKEN cấp.
/// Chúng chỉ giúp dựng chuỗi khi chữ ký hoặc token không kèm CA trung gian; điểm tin cậy vẫn là hai gốc quốc gia. Giữ
/// cả bản đã hết hạn để kiểm được chữ ký cũ có dấu thời gian.
pub static PINNED_CAS: &[PinnedCa] = &[
    PinnedCa {
        role: CaRole::RootG1,
        file_name: ca::ROOT_G1_FILE,
        sha256_hex: ca::ROOT_G1_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/rootca.crt"),
    },
    PinnedCa {
        role: CaRole::SubCaG1,
        file_name: ca::SUB_CA_G1_FILE,
        sha256_hex: ca::SUB_CA_G1_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/cp.crt"),
    },
    PinnedCa {
        role: CaRole::RootG2,
        file_name: ca::ROOT_G2_FILE,
        sha256_hex: ca::ROOT_G2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/rootcag2.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateG2,
        file_name: ca::DCS_CA_G2_FILE,
        sha256_hex: ca::DCS_CA_G2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/dcscag2.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateG2,
        file_name: ca::CP_G2_FILE,
        sha256_hex: ca::CP_G2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/cpg2.crt"),
    },
    PinnedCa {
        role: CaRole::RootQuocGia,
        file_name: ca::QG_G2_FILE,
        sha256_hex: ca::QG_G2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/vnrca-g2.crt"),
    },
    PinnedCa {
        role: CaRole::RootQuocGiaUsbToken,
        file_name: ca::QG_USBTOKEN_FILE,
        sha256_hex: ca::QG_USBTOKEN_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/vnrca-usbtoken.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: ca::VNPT_SHA2_FILE,
        sha256_hex: ca::VNPT_SHA2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/vnpt-ca-sha2.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: ca::VNPT_SHA256_FILE,
        sha256_hex: ca::VNPT_SHA256_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/vnpt-ca-sha256.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: ca::VIETTEL_SHA2_FILE,
        sha256_hex: ca::VIETTEL_SHA2_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/viettel-ca-sha2.crt"),
    },
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: ca::VIETTEL_SHA256_FILE,
        sha256_hex: ca::VIETTEL_SHA256_SHA256,
        pem: include_bytes!("../../../../../assets/ky_so/ca/viettel-ca-sha256.crt"),
    },
    // BkavCA RS (hết hạn 2027-07-07)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/bkavca-rs.crt",
        sha256_hex: "28EB55727B391958AB7060FEF404D283D7EC444534E5E0F818345710D284A145",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/bkavca-rs.crt"),
    },
    // BkavCA SHA256 (hết hạn 2029-05-09)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/bkavca-sha256.crt",
        sha256_hex: "B30C57C89FADDEE48B3614AF59645BD6871CCA2DC6506243CAFAAFF44154A919",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/bkavca-sha256.crt"),
    },
    // CA2 (hết hạn 2025-03-06)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/ca2-sha256.crt",
        sha256_hex: "9D01E5163B90D68594A2A708D5AFADBC59B24307349251397CDFC74627A606CB",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/ca2-sha256.crt"),
    },
    // CA2 (hết hạn 2029-08-30)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/ca2-sha256-2024.crt",
        sha256_hex: "44D0592A0A51580315C9CB4AF1768FBB3CF30B57AD7CC4F3F016D666E3CA0688",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/ca2-sha256-2024.crt"),
    },
    // CA2 RS (hết hạn 2028-04-17)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/ca2-rs.crt",
        sha256_hex: "3CF65289D5EC520D84157AC9B3A528384D8ACC779849B799630A46CDE5039736",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/ca2-rs.crt"),
    },
    // CMC Certification Authority (hết hạn 2025-04-24)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/cmc-ca-sha256.crt",
        sha256_hex: "EE2B741C3E2E15CCD843FD86F367F3A06C40B7521D2812526790837A8B65C5EC",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/cmc-ca-sha256.crt"),
    },
    // CMC-CA (hết hạn 2030-01-16)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/cmc-ca.crt",
        sha256_hex: "BE9F053548B68261FE90EE7D4E8C32CD1250761ABC5ED6333D58D22C70FDF044",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/cmc-ca.crt"),
    },
    // CMC-CA RS (hết hạn 2030-04-17)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/cmc-ca-rs.crt",
        sha256_hex: "9083CC31662DFE9882C9896D3FCDF682101A00E8508826965E8CABAC371F960E",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/cmc-ca-rs.crt"),
    },
    // E-CA (hết hạn 2028-07-06)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/e-ca.crt",
        sha256_hex: "43734C6D4CD44851F73E531AC83B54498CE52ACC86798B56AB6CF9B29AC6E9CB",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/e-ca.crt"),
    },
    // EASYCA (hết hạn 2025-06-01)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/easyca-sha256.crt",
        sha256_hex: "226FF88E9B3BC23BC756425E6A5236895F04AD72FB48D1A3242F4389259CE487",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/easyca-sha256.crt"),
    },
    // EASYCA (hết hạn 2029-11-12)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/easyca-usb-2024.crt",
        sha256_hex: "CD2171C4532D0DCF743B8C178968BCC17189E735ED11BB44C4D54CF197FA54EA",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/easyca-usb-2024.crt"),
    },
    // EASYCA REMOTE SIGNING (hết hạn 2028-12-15)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/easyca-remote-signing.crt",
        sha256_hex: "6C2DB621925EB31009B97E5CEEC268F1683B54997114FD729E79C817C42D867B",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/easyca-remote-signing.crt"),
    },
    // EFY-CA (hết hạn 2024-12-23)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/efy-ca-sha-256.crt",
        sha256_hex: "275A08F681E61F8505D773F9BB03F6CDE11FE6ED84172C2A736CF5C6C2131202",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/efy-ca-sha-256.crt"),
    },
    // EFY-CA SHA256 R1 (hết hạn 2029-12-27)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/efy-ca-sha256-r1.crt",
        sha256_hex: "7CAE1BE881B82FB6E2958F1715360210A52B9CBFDB1765E8D560422B180823FB",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/efy-ca-sha256-r1.crt"),
    },
    // FPT Certification Authority RS (hết hạn 2027-01-25)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/fpt-certification-authority-rs.crt",
        sha256_hex: "CB60732F9C58044304B53AC90941C188CFB733EC5A507E5A2F057EC7F511D972",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/fpt-certification-authority-rs.crt"),
    },
    // FPT Certification Authority SHA256 (hết hạn 2025-04-17)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/fpt-ca-sha256.crt",
        sha256_hex: "617743E4F3D98F0B08EEB40BB77B29C7D04A23776F1044789598B32800C2C2B1",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/fpt-ca-sha256.crt"),
    },
    // FPT Certification Authority SHA256 (hết hạn 2030-01-07)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/fpt-sha256-2025.crt",
        sha256_hex: "D36F1110D4BBF11BC80A312830FF4078509F55D9099A4E913D4743BE5B903B06",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/fpt-sha256-2025.crt"),
    },
    // FastCA SHA-256 (hết hạn 2025-12-22)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/fastca-sha-256.crt",
        sha256_hex: "BCE53BFC017DC917CCAC7F314BCDDF257C53EC8FFC0165F33A80558DEDED01F1",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/fastca-sha-256.crt"),
    },
    // FastCA SHA-256 R1 (hết hạn 2030-01-22)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/fastca-sha-256-r1.crt",
        sha256_hex: "A6DBC6801E3AC5A057007170519D34DA4AA3A5051AA106360685581B21D14B87",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/fastca-sha-256-r1.crt"),
    },
    // HILO-CA SHA-256 (hết hạn 2027-01-04)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/hilo-ca-sha-256.crt",
        sha256_hex: "32F33EA0C2F1E75F13A76049F27027153F5F2FBD157F0AAD2B5F8E518A9D78F4",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/hilo-ca-sha-256.crt"),
    },
    // I-CA (hết hạn 2027-01-24)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/i-ca.crt",
        sha256_hex: "947D12EBB482A9DAB1079B0792D64E47775A94F2B4A8B4143909B65286BC5303",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/i-ca.crt"),
    },
    // IntrustCA Remote Signing (hết hạn 2028-11-17)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/intrustca-remote-signing.crt",
        sha256_hex: "132ACF3A453FA1D9DAE99F50B48B7B053AAC819AACDA7FAB1D86160CAB7DEA60",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/intrustca-remote-signing.crt"),
    },
    // MATBAO-CA (hết hạn 2027-12-21)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/matbao-ca.crt",
        sha256_hex: "AB5C2034DD302102011A7ABFB3386044FA2ED79AB9D2DA22789457B3F9DD3434",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/matbao-ca.crt"),
    },
    // MATBAO-CA RSS (hết hạn 2030-03-13)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/matbao-ca-rss.crt",
        sha256_hex: "3E899AA839CB598F320260C41CBDDE8C254A0484E2FECD495CEE96F7B0647579",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/matbao-ca-rss.crt"),
    },
    // MISA-CA (hết hạn 2024-11-20)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/misa-ca.crt",
        sha256_hex: "C8B3186A611DD6A9445924CDC6A950D1592777935310983E6E56861AC8C92337",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/misa-ca.crt"),
    },
    // MISA-CA RS (hết hạn 2026-12-03)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/misa-ca-rs.crt",
        sha256_hex: "6F471D7820E7608AA7E83525617DC7C65932D9CC3D6E550383C8056764451B2C",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/misa-ca-rs.crt"),
    },
    // MISA-CA SHA256 (hết hạn 2029-05-14)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/misa-ca-sha256-2024.crt",
        sha256_hex: "8D37501361C79A128D43976114289D3493D99F0FA344382598560AA99A89FB9C",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/misa-ca-sha256-2024.crt"),
    },
    // MK CA - OneCA (hết hạn 2030-12-24)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/mkcausbtoken.crt",
        sha256_hex: "0DD0DF0E33E10A4A7BE67623251D7BAC4BF4D5188CAEB33CD528C26A8C5AA5AC",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/mkcausbtoken.crt"),
    },
    // MOBIFONE CA (hết hạn 2028-09-18)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/mobifone-ca.crt",
        sha256_hex: "ED31364F2F27BA8A8D3F8AF7AC3950492D603E5638ECA35682647942C9E47F5B",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/mobifone-ca.crt"),
    },
    // MOBIFONE CA SIMPKI (hết hạn 2030-01-16)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/mobifone-ca-simpki.crt",
        sha256_hex: "95065D73314631709AB5C4C2C929F9DF870B93E124A109E2A165B3064F8CCF4B",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/mobifone-ca-simpki.crt"),
    },
    // NC-CA SHA-256 (hết hạn 2025-01-08)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/nc-ca.crt",
        sha256_hex: "CF93C60D498E7976ACBD5F7C873FAA1FFE0ECDB75F63CC64D14432996F832682",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/nc-ca.crt"),
    },
    // NC-CA SHA256 (hết hạn 2029-06-24)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/nc-ca-sha256.crt",
        sha256_hex: "9BBADCC2CE574B351D6FEF7BBA513389C6E59A34125EAF8DCDC2AC5B877E76CC",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/nc-ca-sha256.crt"),
    },
    // NEWTEL-CA SHA-256 v2 (hết hạn 2030-06-23)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/newtel-ca-sha-256-v2.crt",
        sha256_hex: "E32106D91CAFA1E0DF61775E7B985084E47CFE3E3E151878AA9BDB5269D4909F",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/newtel-ca-sha-256-v2.crt"),
    },
    // Newtel Certification Authority (hết hạn 2025-06-26)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/newtel-ca-sha256.crt",
        sha256_hex: "D8F666E224753EEAC2C4C82FF53AF4545BA948FB023706059A7D865C72AC6B99",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/newtel-ca-sha256.crt"),
    },
    // ONE-CA SHA-256 (hết hạn 2027-03-03)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/one-ca-sha-256.crt",
        sha256_hex: "1E52E66B27C37F4B349DC5022A2186F8E2204AFD1D25515C4E699A1B33D58E26",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/one-ca-sha-256.crt"),
    },
    // ONE-CA SHA-256 V2 (hết hạn 2031-07-12)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/one-ca-sha-256-v2.crt",
        sha256_hex: "C35AB20E95E926E16D5B7C8CCDC536904695F6E23507DFEAFA68A92696AF2A8C",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/one-ca-sha-256-v2.crt"),
    },
    // SAFE-CA SHA-256 2020 (hết hạn 2025-11-27)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/safe-ca-sha-256.crt",
        sha256_hex: "12D98389081BCC3AB74F30626309E1A734F0376D907455D987A96F6688883DB4",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/safe-ca-sha-256.crt"),
    },
    // SAFE-CA SHA-256 2024 (hết hạn 2029-12-03)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/safe-ca-sha-256-2024.crt",
        sha256_hex: "D90D40EC121E84145A6A6B8E25DEB897E12E9AC2E88C3587A19F49DB47E8C2B3",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/safe-ca-sha-256-2024.crt"),
    },
    // SAVIS TrustCA RS (hết hạn 2026-12-22)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/savis-trustca-rs.crt",
        sha256_hex: "7CD875DD3683C8149E166A4462704A372B63EFB024A033DDBE9746E5DA6554E3",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/savis-trustca-rs.crt"),
    },
    // SmartSign (hết hạn 2025-05-19)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/smartsign-sha256.crt",
        sha256_hex: "45950074401DF0BDEE754DA644930A03B215E9BF90EEB5D469ECFBC2A74C4388",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/smartsign-sha256.crt"),
    },
    // SmartSign (hết hạn 2028-02-24)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/smartsign-2023.crt",
        sha256_hex: "4F87358CB360C4562F433DB6F48D8858F80D730BA92797661424AEED903D5975",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/smartsign-2023.crt"),
    },
    // SmartSign (hết hạn 2031-11-02)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/smartsign-2026.crt",
        sha256_hex: "0F6E225A9080B16ADA816B92696A8B1BB466345B4D80D3A04964FEDF63F67E4E",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/smartsign-2026.crt"),
    },
    // T-VAN HILO (hết hạn 2031-09-23)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/hilo-ca-sha-256-2026-2031.crt",
        sha256_hex: "13305BE39629B20159999299546B5CE1EB6D3564154CA47F983F5E62D69832B9",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/hilo-ca-sha-256-2026-2031.crt"),
    },
    // TrustCA - SHA256 (hết hạn 2024-09-06)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/trustca-sha-256.crt",
        sha256_hex: "536AE18F73184702495C5CDC6B168CB5955B62500B841B4BF71D81CEC993F2B1",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/trustca-sha-256.crt"),
    },
    // TrustCA Qualified Timestamping CA (hết hạn 2026-03-03)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/trustca-qualified-timestamping-ca.crt",
        sha256_hex: "B5D2F64C02173E19C722FD27096EDE0F394E76A416367E8A9A0BAE582C0FF0A0",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/trustca-qualified-timestamping-ca.crt"),
    },
    // TrustCA-G2 SHA256 (hết hạn 2029-08-21)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/trustca-g2-sha256.crt",
        sha256_hex: "1FF6F8C5F3300A3F860958F27AC1067741F256E3EEA5516D5D42E3D658A1B84B",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/trustca-g2-sha256.crt"),
    },
    // VNPAY-CA RS (hết hạn 2028-10-20)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/vnpay-ca-rs.crt",
        sha256_hex: "BEF1B636F550766983869941BAB064C144C48A7E04213519267700B84459674C",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/vnpay-ca-rs.crt"),
    },
    // VNPAY-CA TOKEN (hết hạn 2029-12-03)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/vnpay-ca-token.crt",
        sha256_hex: "86424BAB05F406DDCED860D3A910A0EA5A00B7301616821E868766AFE60A7AD7",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/vnpay-ca-token.crt"),
    },
    // VNPT SmartCA RS (hết hạn 2026-11-18)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/vnpt-smartca-rs.crt",
        sha256_hex: "95CF8F36C986E0C0F7E03761B17D7804072CB644B235A8F1C62107F8804A4889",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/vnpt-smartca-rs.crt"),
    },
    // Viettel-CA RS (hết hạn 2027-09-26)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/viettel-ca-rs.crt",
        sha256_hex: "860BCBE22FDC6757FE03B4597F7C61CA7F36E13CEB74A78CBEFC9C5B267B8662",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/viettel-ca-rs.crt"),
    },
    // WINCA (hết hạn 2027-06-15)
    PinnedCa {
        role: CaRole::IntermediateQuocGia,
        file_name: "cong-cong/winca.crt",
        sha256_hex: "ACB6A4955B5E3FED58BF1F63070DBD33B56006F43532983A543372BA88232ADC",
        pem: include_bytes!("../../../../../assets/ky_so/ca/cong-cong/winca.crt"),
    },
];

/// Thông tin đọc được từ một chứng thư CA đã qua kiểm tra ghim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaInfo {
    pub role: CaRole,
    pub file_name: &'static str,
    pub subject: String,
    pub issuer: String,
    /// Số serial dạng hex viết hoa, big-endian.
    pub serial_hex: String,
    /// Thời điểm bắt đầu và hết hiệu lực, giờ UTC.
    pub not_before: String,
    pub not_after: String,
    pub sha256_hex: String,
}

impl PinnedCa {
    pub const fn role(&self) -> CaRole {
        self.role
    }

    pub const fn file_name(&self) -> &'static str {
        self.file_name
    }

    /// Giá trị SHA-256 được ghim (hex viết hoa).
    pub const fn pinned_sha256_hex(&self) -> &'static str {
        self.sha256_hex
    }

    /// Giải mã PEM và trả về DER, chỉ khi SHA-256 của DER khớp giá trị ghim.
    pub fn verified_der(&self) -> Result<Vec<u8>> {
        let der = decode_pem_certificate(self.pem)
            .map_err(|detail| self.error(format!("không đọc được nội dung PEM ({detail})")))?;

        let actual = sha256_hex(&der);
        if !actual.eq_ignore_ascii_case(self.sha256_hex) {
            return Err(self.error(format!(
                "SHA-256 là {actual}, khác giá trị ghim {}",
                self.sha256_hex
            )));
        }
        Ok(der)
    }

    /// Chứng thư đã qua kiểm tra ghim.
    pub fn certificate(&self) -> Result<Certificate> {
        let der = self.verified_der()?;
        Certificate::from_der(&der)
            .map_err(|e| self.error(format!("không phải chứng thư X.509 hợp lệ ({e})")))
    }

    /// Thông tin tóm tắt của chứng thư đã qua kiểm tra ghim.
    pub fn info(&self) -> Result<CaInfo> {
        let der = self.verified_der()?;
        let cert = Certificate::from_der(&der)
            .map_err(|e| self.error(format!("không phải chứng thư X.509 hợp lệ ({e})")))?;
        let tbs = cert.tbs_certificate();
        Ok(CaInfo {
            role: self.role,
            file_name: self.file_name,
            subject: tbs.subject().to_string(),
            issuer: tbs.issuer().to_string(),
            serial_hex: hex_upper(tbs.serial_number().as_bytes()),
            not_before: tbs.validity().not_before.to_string(),
            not_after: tbs.validity().not_after.to_string(),
            sha256_hex: sha256_hex(&der),
        })
    }

    fn error(&self, detail: String) -> LoiKy {
        LoiKy::new(
            ErrorCode::InternalError,
            format!(
                "Chứng thư CA {} ({}) nhúng trong ứng dụng không dùng được: {detail}. \
                 Bản cài có thể đã bị hỏng hoặc bị sửa, vui lòng cài lại từ nguồn chính thức.",
                self.file_name,
                self.role.label()
            ),
        )
    }
}

/// Kiểm tra toàn bộ chứng thư CA nhúng khớp giá trị ghim. Gọi một lần lúc khởi động.
pub fn verify_pinned_cas() -> Result<()> {
    PINNED_CAS
        .iter()
        .try_for_each(|ca| ca.verified_der().map(|_| ()))
}

/// SHA-256 dạng hex viết hoa.
pub fn sha256_hex(data: &[u8]) -> String {
    hex_upper(Sha256::digest(data).as_slice())
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_embedded_cas_match_their_pins() {
        verify_pinned_cas().unwrap();
        for ca in PINNED_CAS {
            assert_eq!(
                sha256_hex(&ca.verified_der().unwrap()),
                ca.pinned_sha256_hex()
            );
        }
    }

    #[test]
    fn sha256_hex_matches_known_vector() {
        // FIPS 180-2, chuỗi "abc".
        assert_eq!(
            sha256_hex(b"abc"),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
    }

    #[test]
    fn wrong_pin_is_rejected_with_internal_error() {
        let tampered = PinnedCa {
            sha256_hex: ca::ROOT_G2_SHA256,
            ..PINNED_CAS[0]
        };
        let err = tampered.verified_der().unwrap_err();
        assert_eq!(err.code, ErrorCode::InternalError);
        assert!(err.message.contains("khác giá trị ghim"), "{}", err.message);
        assert!(err.message.contains(ca::ROOT_G1_FILE), "{}", err.message);
    }

    #[test]
    fn pem_with_lines_longer_than_64_columns_is_accepted() {
        // cpg2.crt ngắt dòng ở 76 ký tự; đây là lý do không dùng bộ đọc PEM chặt theo RFC 7468.
        let cpg2 = PINNED_CAS
            .iter()
            .find(|c| c.file_name() == ca::CP_G2_FILE)
            .unwrap();
        let longest = cpg2
            .pem
            .split(|b| *b == b'\n')
            .map(<[u8]>::len)
            .max()
            .unwrap();
        assert!(
            longest > 64,
            "cpg2.crt không còn dòng dài hơn 64 ký tự: {longest}"
        );
        cpg2.verified_der().unwrap();
    }

    #[test]
    fn non_certificate_pem_is_rejected() {
        let not_pem = PinnedCa {
            pem: b"khong phai PEM",
            ..PINNED_CAS[0]
        };
        assert_eq!(
            not_pem.verified_der().unwrap_err().code,
            ErrorCode::InternalError
        );
    }

    #[test]
    fn hierarchy_is_two_roots_each_issuing_its_own_cas() {
        let info = |file: &str| {
            PINNED_CAS
                .iter()
                .find(|c| c.file_name() == file)
                .unwrap()
                .info()
                .unwrap()
        };
        let root_g1 = info(ca::ROOT_G1_FILE);
        let root_g2 = info(ca::ROOT_G2_FILE);
        assert_eq!(root_g1.issuer, root_g1.subject);
        assert_eq!(root_g2.issuer, root_g2.subject);
        assert_ne!(root_g1.subject, root_g2.subject);

        assert_eq!(info(ca::SUB_CA_G1_FILE).issuer, root_g1.subject);
        // Cả hai CA trung gian G2 đều do Root G2 cấp trực tiếp (không nối tiếp nhau).
        assert_eq!(info(ca::DCS_CA_G2_FILE).issuer, root_g2.subject);
        assert_eq!(info(ca::CP_G2_FILE).issuer, root_g2.subject);
    }

    #[test]
    fn ca_cong_cong_vnpt_viettel_do_root_quoc_gia_g2_cap() {
        let info = |file: &str| PINNED_CAS.iter().find(|c| c.file_name() == file).unwrap().info().unwrap();
        let qg = info(ca::QG_G2_FILE);
        let usb = info(ca::QG_USBTOKEN_FILE);
        assert_eq!(qg.issuer, qg.subject);
        assert_eq!(usb.issuer, usb.subject);
        for f in [ca::VNPT_SHA2_FILE, ca::VNPT_SHA256_FILE, ca::VIETTEL_SHA2_FILE, ca::VIETTEL_SHA256_FILE] {
            assert_eq!(info(f).issuer, qg.subject, "{f}");
        }
    }

    #[test]
    fn every_ca_parses_as_x509_and_roles_are_complete() {
        for ca in PINNED_CAS {
            let info = ca.info().unwrap();
            assert!(!info.subject.is_empty(), "{}", ca.file_name());
            assert!(!info.serial_hex.is_empty(), "{}", ca.file_name());
        }
        let count = |role| PINNED_CAS.iter().filter(|c| c.role() == role).count();
        assert_eq!(count(CaRole::RootG1), 1);
        assert_eq!(count(CaRole::SubCaG1), 1);
        assert_eq!(count(CaRole::RootG2), 1);
        assert_eq!(count(CaRole::IntermediateG2), 2);
        assert_eq!(count(CaRole::RootQuocGia), 1);
        assert_eq!(count(CaRole::RootQuocGiaUsbToken), 1);
        assert_eq!(count(CaRole::IntermediateQuocGia), 55, "VNPT-CA, Viettel-CA và các CA công cộng khác dưới gốc quốc gia");
    }
}
