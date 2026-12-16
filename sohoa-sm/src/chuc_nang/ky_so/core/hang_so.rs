//! Hằng số của Ký số: OID, kích thước vùng chữ ký, CA được ghim, giới hạn khối hiển thị.
//!
//! Giá trị lấy từ bản ký số cũ, không viết cứng lại ở nơi xử lý.

/// Múi giờ dùng khi ghi ngày giờ vào chữ ký.
pub mod app {
    /// Múi giờ Việt Nam cố định UTC+07:00, không có giờ mùa hè.
    pub const VIETNAM_UTC_OFFSET_SECONDS: i32 = 7 * 3600;
}

/// Ký số và dấu thời gian (`SigningConstants.cs`, `PdfSigner.cs`, `PdfIncrementalSigner.cs`).
pub mod signing {
    pub const TSA_URL: &str = "http://tsa.ca.gov.vn/";
    pub const TSA_CONTENT_TYPE: &str = "application/timestamp-query";
    pub const TSA_REPLY_CONTENT_TYPE: &str = "application/timestamp-reply";
    pub const TSA_TIMEOUT_SECONDS: u64 = 180;
    /// Thời hạn hỏi giờ máy chủ TSA ở đầu lô ký . Quá hạn hoặc lỗi mạng thì ký theo giờ máy tính.
    pub const TSA_PROBE_TIMEOUT_SECONDS: u64 = 15;
    /// Số yêu cầu TSA đồng thời tối đa (`MaxTsaConcurrency = MaxDegreeOfParallelism`).
    pub const MAX_TSA_CONCURRENCY: usize = 8;
    /// Độ dài nonce RFC 3161 tính bằng byte (`TimestampClient.cs`: `GetBytes(8)`).
    pub const TSA_NONCE_BYTES: usize = 8;

    pub const PDF_FILTER: &str = "Adobe.PPKLite";
    pub const PDF_SUB_FILTER: &str = "ETSI.CAdES.detached";

    /// Chỗ trống `/Contents` tính bằng byte (`CadesSigner.GetSignatureSizeAsync`: `32 * 1024`).
    pub const SIGNATURE_CONTENTS_BYTES: usize = 32 * 1024;
    /// Độ rộng cố định của mỗi số trong `/ByteRange` (`ByteRangeFieldWidth`).
    pub const BYTE_RANGE_FIELD_WIDTH: usize = 10;
    /// Tiền tố tên field chữ ký, nối với số object của field.
    pub const SIGNATURE_FIELD_NAME_PREFIX: &str = "SaoMai_Signature_";

    pub const DEFAULT_REASON: &str = "Ký số tài liệu";
    pub const DEFAULT_LOCATION: &str = "Việt Nam";

    /// Số luồng ký: `clamp(số CPU, MIN, MAX)`.
    pub const MIN_PARALLELISM: usize = 2;
    pub const MAX_PARALLELISM: usize = 8;

    /// Chu kỳ kiểm tra token còn cắm hay không.
    pub const TOKEN_MONITOR_INTERVAL_SECONDS: u64 = 2;
    /// Kích thước dữ liệu ngẫu nhiên dùng để ký thử trước lô.
    pub const PREFLIGHT_TEST_DATA_BYTES: usize = 32;

    /// Hậu tố file kết quả của bản 1.4.0: `<tên>_daky_<yyyyMMdd_HHmmss>.pdf`.
    /// Bản 1.5.0 không dùng để đặt tên nữa, chỉ giữ để nhận ra file do bản cũ tạo.
    pub const LEGACY_SIGNED_FILE_SUFFIX: &str = "_daky_";
    /// Thời hạn một lệnh ký trên token; quá hạn coi là middleware không trả lời.
    pub const SIGN_TIMEOUT_SECONDS: u64 = 30;
}

/// Thư mục và tên file kết quả.
pub mod output {
    /// Hậu tố của thư mục kết quả: `<thư mục nguồn>_DaKySo`.
    pub const SIGNED_FOLDER_SUFFIX: &str = "_DaKySo";
    /// Hậu tố tên file khi lưu cạnh file gốc.
    pub const SIGNED_FILE_SUFFIX: &str = "_signed";
    pub const TEMP_EXTENSION: &str = ".tmp";
}

/// OID dùng khi ký và xác minh (`SigningConstants.cs`, `SignatureConstants.cs`, `PdfSigner.cs`).
pub mod oid {
    pub const SHA256: &str = "2.16.840.1.101.3.4.2.1";
    pub const SIGNATURE_TIME_STAMP_TOKEN: &str = "1.2.840.113549.1.9.16.2.14";
    pub const SIGNING_CERTIFICATE_V2: &str = "1.2.840.113549.1.9.16.2.47";
    pub const SIGNING_TIME: &str = "1.2.840.113549.1.9.5";
    pub const EKU_TIME_STAMPING: &str = "1.3.6.1.5.5.7.3.8";
}

/// Chứng thư CA được ghim: của Ban Cơ yếu (`SignatureConstants.cs`) và của Root CA quốc gia (NEAC, gốc của CA công
/// cộng VNPT-CA, Viettel-CA...).
///
/// Giá trị ghim là SHA-256 của chứng thư ở dạng DER (không phải băm của file PEM).
pub mod ca {
    pub const ROOT_G1_FILE: &str = "rootca.crt";
    pub const ROOT_G1_SHA256: &str =
        "F7BC89054CEC7F12730D7B8CD3EB7955B163835087E5EB873EDFB584763B3F90";

    pub const SUB_CA_G1_FILE: &str = "cp.crt";
    pub const SUB_CA_G1_SHA256: &str =
        "75E969C07BA35C29C72BBC1BFB880F20F3891A619B00B77EB02CA6160736A1FE";

    /// Root G2 cũng là gốc của chuỗi TSA.
    pub const ROOT_G2_FILE: &str = "rootcag2.crt";
    pub const ROOT_G2_SHA256: &str =
        "F04BA4B459A7C9A1B971AD9B1CB833E695A80C79AEA63B174B66A70EDFE2FDB8";

    pub const DCS_CA_G2_FILE: &str = "dcscag2.crt";
    pub const DCS_CA_G2_SHA256: &str =
        "E4B402E3CB4CACC0A20D21FA49BCE76BEB4EB47BA7FFB7A8F71C554DBE561A81";

    pub const CP_G2_FILE: &str = "cpg2.crt";
    pub const CP_G2_SHA256: &str =
        "D8CAB7A4AEF92E6BB2509D7C61CEE7B44F3731B2D21074963530277B366FAE4B";

    /// Vietnam National Root CA (G2, SHA-256): gốc của các CA công cộng đang cấp USB token.
    pub const QG_G2_FILE: &str = "vnrca-g2.crt";
    pub const QG_G2_SHA256: &str =
        "BAC8BF609AB420A8EE1780D74F4DE5C7F7184959D2A7375B0A75E4C29F0908E7";

    /// Vietnam National Root CA - USBTOKEN (2025): gốc dành cho USB token đời sau.
    pub const QG_USBTOKEN_FILE: &str = "vnrca-usbtoken.crt";
    pub const QG_USBTOKEN_SHA256: &str =
        "41803135F13A6359866E7E6F76DAFD598D496836944A52DD1FAD66B3BF2EE63B";

    /// Vietnam National Root CA - RS (2025, Bộ KH&CN): gốc của CA ký số từ xa đời sau (VNPT SmartCA RS 2026…).
    pub const QG_RS_FILE: &str = "vnrca-rs.crt";
    pub const QG_RS_SHA256: &str =
        "12AFEBA2545F6FC0F31EC130F31BF2D16184A2B5B7CEBCB43CFD1BA35DD4EA46";

    /// CA trung gian dưới Root CA quốc gia G2, ghim để dựng được chuỗi khi chữ ký / token không kèm CA trung gian.
    /// Bản SHA-256 đã hết hạn (2025) vẫn giữ để kiểm chữ ký cũ.
    pub const VNPT_SHA2_FILE: &str = "vnpt-ca-sha2.crt";
    pub const VNPT_SHA2_SHA256: &str =
        "7D6BA5245317F9ED5D8BC765A4634D26AC6340D36B9F584DF3B52D9C4A81A306";
    pub const VNPT_SHA256_FILE: &str = "vnpt-ca-sha256.crt";
    pub const VNPT_SHA256_SHA256: &str =
        "4D1FEF4555A888AF4D5B036A7450E32A7691235F0543F4B8584EDB918BDD1333";
    pub const VIETTEL_SHA2_FILE: &str = "viettel-ca-sha2.crt";
    pub const VIETTEL_SHA2_SHA256: &str =
        "DCC79CACD7C7D639ED7E253E1EE780C90CCACD4CFC8CA57954D54C624A7F72E4";
    pub const VIETTEL_SHA256_FILE: &str = "viettel-ca-sha256.crt";
    pub const VIETTEL_SHA256_SHA256: &str =
        "555F4423A0290F0A5D8F94B4F8AD82F5281158E3D8C7C1CB2113A62BFA4CB4C9";
}

/// Xác minh chữ ký (`SignatureConstants.cs`).
pub mod verify {
    /// Một số phần mềm ghi giờ địa phương (UTC+7) nhưng đánh dấu là UTC trong `signing-time`.
    pub const SIGNER_LOCAL_TIME_QUIRK_HOURS: i64 = 7;
    pub const SIGNER_LOCAL_TIME_QUIRK_WINDOW_SECONDS: i64 = 3600;
    /// Dung sai đồng hồ giữa giờ tự khai và giờ TSA.
    pub const TSA_CLOCK_SKEW_GRACE_SECONDS: i64 = 60;
}

/// Khối chữ ký hiển thị trên trang (`SigningConstants.cs`).
pub mod appearance {
    /// Cỡ khối mặc định tính bằng điểm, trên trang tham chiếu A4.
    pub const WIDTH_PT: f64 = 170.0;
    pub const HEIGHT_PT: f64 = 30.0;
    /// Cỡ khối mặc định khi ảnh nằm trên / dưới chữ (kiểu "Ảnh + thông tin"): hẹp và cao hơn để ảnh đủ lớn.
    pub const STACKED_WIDTH_PT: f64 = 130.0;
    pub const STACKED_HEIGHT_PT: f64 = 66.0;
    pub const REFERENCE_PAGE_WIDTH_PT: f64 = 595.0;
    pub const REFERENCE_PAGE_HEIGHT_PT: f64 = 842.0;
    /// Lề an toàn giữ khối chữ ký nằm trong trang.
    pub const PAGE_MARGIN_PT: f64 = 8.0;

    pub const DEFAULT_FONT_FAMILY: &str = "Times New Roman";
    pub const FONT_FAMILIES: [&str; 5] = [
        "Times New Roman",
        "Arial",
        "Verdana",
        "Georgia",
        "Courier New",
    ];
    pub const DEFAULT_FONT_SIZE_PT: f64 = 10.0;
    pub const MIN_FONT_SIZE_PT: f64 = 6.0;
    pub const MAX_FONT_SIZE_PT: f64 = 72.0;
    pub const DEFAULT_TEXT_COLOR: &str = "#000000";
}

/// Ảnh dấu đỏ, chữ ký tươi (`StampImageConstants.cs`).
pub mod stamp_image {
    pub const ALLOWED_EXTENSIONS: [&str; 3] = [".png", ".jpg", ".jpeg"];
    pub const MAX_BYTES: u64 = 5 * 1024 * 1024;

    pub const DARKNESS_DEFAULT: i32 = 140;
    pub const DARKNESS_MIN: i32 = 40;
    pub const DARKNESS_MAX: i32 = 250;
    pub const DARKNESS_BRIGHTNESS_FACTOR: f64 = 0.5;
    pub const DARKNESS_MIN_BRIGHTNESS: f64 = 0.5;

    pub const STROKE_DEFAULT: i32 = 100;
    pub const STROKE_MIN: i32 = 0;
    pub const STROKE_MAX: i32 = 200;
    /// Bán kính nét = `bề rộng ảnh × STROKE_RADIUS_RATIO × nét / 100`.
    pub const STROKE_RADIUS_RATIO: f64 = 0.35 / 158.0;
    pub const STROKE_DIRECTIONS: usize = 8;
}

/// Nhận diện token phần cứng theo tên provider (`SigningConstants.cs`).
/// So khớp không phân biệt hoa thường, theo kiểu "tên provider có chứa".
pub mod token {
    /// `viettel`: CSP/KSP của Viettel-CA (`Viettel Group CSP V6.0`, `Viettel-CA Key Storage Provider V6.0`) không
    /// chứa dấu hiệu chung nào. VNPT-CA (`VNPT-CA Ace PKI Token CSP`, `SecureToken Key Storage Provider`) đã khớp
    /// `token`, thêm `vnpt` cho chắc khi tên đổi theo phiên bản.
    pub const HARDWARE_PROVIDER_MARKERS: [&str; 12] = [
        "smart card",
        "bit4id",
        "vgca",
        "token",
        "etoken",
        "safenet",
        "gemalto",
        "thales",
        "epass",
        "feitian",
        "viettel",
        "vnpt",
    ];

    pub const SOFTWARE_PROVIDER_MARKERS: [&str; 5] = [
        "microsoft software key storage provider",
        "microsoft enhanced cryptographic provider",
        "microsoft base cryptographic provider",
        "microsoft strong cryptographic provider",
        "microsoft enhanced rsa and aes cryptographic provider",
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca_pins_are_64_uppercase_hex_chars() {
        for pin in [
            ca::ROOT_G1_SHA256,
            ca::SUB_CA_G1_SHA256,
            ca::ROOT_G2_SHA256,
            ca::DCS_CA_G2_SHA256,
            ca::CP_G2_SHA256,
            ca::QG_G2_SHA256,
            ca::QG_USBTOKEN_SHA256,
            ca::QG_RS_SHA256,
            ca::VNPT_SHA2_SHA256,
            ca::VNPT_SHA256_SHA256,
            ca::VIETTEL_SHA2_SHA256,
            ca::VIETTEL_SHA256_SHA256,
        ] {
            assert_eq!(pin.len(), 64);
            assert!(pin.chars().all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)));
        }
    }

    #[test]
    fn default_font_is_in_allowed_list() {
        assert!(appearance::FONT_FAMILIES.contains(&appearance::DEFAULT_FONT_FAMILY));
    }

    #[test]
    fn slider_defaults_are_inside_ranges() {
        use stamp_image::*;
        assert!((DARKNESS_MIN..=DARKNESS_MAX).contains(&DARKNESS_DEFAULT));
        assert!((STROKE_MIN..=STROKE_MAX).contains(&STROKE_DEFAULT));
        assert!(
            (appearance::MIN_FONT_SIZE_PT..=appearance::MAX_FONT_SIZE_PT)
                .contains(&appearance::DEFAULT_FONT_SIZE_PT)
        );
    }

    #[test]
    fn software_markers_do_not_overlap_hardware_markers() {
        // Provider phần mềm được loại trước rồi mới xét dấu hiệu phần cứng; hai danh sách chồng nhau thì
        // thứ tự kiểm tra sẽ ảnh hưởng kết quả.
        for soft in token::SOFTWARE_PROVIDER_MARKERS {
            for hard in token::HARDWARE_PROVIDER_MARKERS {
                assert!(!soft.contains(hard), "{soft} chứa dấu hiệu phần cứng {hard}");
            }
        }
    }
}
