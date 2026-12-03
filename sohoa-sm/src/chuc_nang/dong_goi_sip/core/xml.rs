//! Sinh XML của gói: `simpledc` (EAD.xml, EAD_DOC_*.xml), METS gốc và METS của `representations/rep1`.
//!
//! Khung bám đúng gói mẫu TT05 (xem `ksts.web-main/.claude/docs/tt05-chuan-sip.md` §3) và `PackageXmlBuilder` của
//! `kssm.be`: `amdSec` rỗng ở cả hai METS, `MDTYPE="DC"` / `1.0.0`, file dùng `ID-{UUID}`, còn lại `uuid-{UUID}`, UUID
//! viết hoa, giờ có mili giây + `+07:00`. Khác bản web một chỗ: `xsi:schemaLocation` viết namespace DILCIS **đúng
//! hoa / thường như khai báo `xmlns`** (`https://DILCIS.eu/…`) — bản web viết thường nên trình kiểm schema không
//! ghép được namespace với file `.xsd`.

use std::fmt::Write as _;

use super::chuan::Truong;

pub const NS_CSIP: &str = "https://DILCIS.eu/XML/METS/CSIPExtensionMETS";
pub const NS_SIP: &str = "https://DILCIS.eu/XML/METS/SIPExtensionMETS";
pub const PROFILE: &str = "https://earkcsip.dilcis.eu/profile/E-ARK-CSIP.xml";
/// Tên phần mềm ghi ở `agent/name` của METS gốc.
pub const TEN_PHAN_MEM: &str = "sohoa-sm";

/// Tham chiếu một file metadata (`dmdSec/mdRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdRef {
    pub dmd_id: String,
    pub md_ref_id: String,
    pub href: String,
    pub size: u64,
    pub checksum: String,
}

/// Một `<file>` trong `fileSec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TepMets {
    pub id: String,
    pub mime: &'static str,
    pub size: u64,
    pub checksum: String,
    pub href: String,
}

/// `uuid-` + UUID v4 viết hoa.
pub fn uuid() -> String {
    format!("uuid-{}", uuid_tran())
}

/// `ID-` + UUID v4 viết hoa (cho `<file>`).
pub fn file_id() -> String {
    format!("ID-{}", uuid_tran())
}

fn uuid_tran() -> String {
    let mut b = [0u8; 16];
    if getrandom::getrandom(&mut b).is_err() {
        // Không lấy được ngẫu nhiên hệ thống (rất hiếm): trộn thời gian + bộ đếm cho khỏi trùng trong một lần chạy
        static DEM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let n = DEM.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as u128;
        b = (t ^ (n << 64) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15)).to_le_bytes();
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// Giờ hiện tại dạng `yyyy-MM-ddTHH:mm:ss.fff+07:00`.
pub fn gio_hien_tai() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string()
}

/// Thoát ký tự XML; bỏ ký tự điều khiển không hợp lệ trong XML 1.0 (hay lẫn khi chép từ Word / PDF).
pub fn thoat(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            '"' => r.push_str("&quot;"),
            '\'' => r.push_str("&apos;"),
            '\t' | '\n' | '\r' => r.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => r.push(c),
        }
    }
    r
}

const KHAI_BAO: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// `<simpledc>` với đủ các trường theo thứ tự chuẩn (trường trống → phần tử rỗng, giữ khung như gói mẫu).
pub fn simpledc(truong: &[Truong], gia_tri: &[String]) -> Vec<u8> {
    let mut s = String::from(KHAI_BAO);
    s.push_str("<simpledc>\n");
    for (i, t) in truong.iter().enumerate() {
        let v = gia_tri.get(i).map_or("", |v| v.trim());
        if v.is_empty() {
            let _ = writeln!(s, "  <{} />", t.khoa);
        } else {
            let _ = writeln!(s, "  <{0}>{1}</{0}>", t.khoa, thoat(v));
        }
    }
    s.push_str("</simpledc>\n");
    s.into_bytes()
}

fn schema_location(tien_to: &str) -> String {
    format!(
        "http://www.loc.gov/METS/ {p}schemas/mets1_12.xsd http://www.w3.org/1999/xlink {p}schemas/xlink.xsd {NS_CSIP} {p}schemas/DILCISExtensionMETS.xsd {NS_SIP} {p}schemas/DILCISExtensionSIPMETS.xsd",
        p = tien_to
    )
}

fn mo_mets(s: &mut String, objid: &str, label: &str, mets_type: &str, tien_to_schema: &str) {
    s.push_str(KHAI_BAO);
    let _ = writeln!(
        s,
        "<mets xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:sip=\"{NS_SIP}\" xmlns:csip=\"{NS_CSIP}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" OBJID=\"{}\" LABEL=\"{}\" TYPE=\"{mets_type}\" csip:CONTENTINFORMATIONTYPE=\"MIXED\" PROFILE=\"{PROFILE}\" xsi:schemaLocation=\"{}\" xmlns=\"http://www.loc.gov/METS/\">",
        thoat(objid),
        thoat(label),
        schema_location(tien_to_schema)
    );
}

fn dmd_sec(s: &mut String, m: &MdRef, gio: &str) {
    let _ = writeln!(s, "  <dmdSec ID=\"{}\" CREATED=\"{gio}\" STATUS=\"CURRENT\">", m.dmd_id);
    let _ = writeln!(
        s,
        "    <mdRef ID=\"{}\" LOCTYPE=\"URL\" MDTYPE=\"DC\" MDTYPEVERSION=\"1.0.0\" xlink:type=\"simple\" xlink:href=\"{}\" MIMETYPE=\"application/xml\" SIZE=\"{}\" CREATED=\"{gio}\" CHECKSUM=\"{}\" CHECKSUMTYPE=\"SHA-256\" />",
        m.md_ref_id,
        thoat(&m.href),
        m.size,
        m.checksum
    );
    s.push_str("  </dmdSec>\n");
}

fn tep(s: &mut String, t: &TepMets, gio: &str) {
    let _ = writeln!(s, "      <file ID=\"{}\" MIMETYPE=\"{}\" SIZE=\"{}\" CREATED=\"{gio}\" CHECKSUM=\"{}\" CHECKSUMTYPE=\"SHA-256\">", t.id, t.mime, t.size, t.checksum);
    let _ = writeln!(s, "        <FLocat xlink:type=\"simple\" xlink:href=\"{}\" LOCTYPE=\"URL\" />", thoat(&t.href));
    s.push_str("      </file>\n");
}

/// Đầu vào METS gốc.
pub struct MetsGoc<'a> {
    pub objid: &'a str,
    pub label: &'a str,
    pub mets_type: &'a str,
    pub gio: &'a str,
    pub ma_phong: &'a str,
    pub file_code: &'a str,
    pub ead: &'a MdRef,
    pub schemas: &'a [TepMets],
    pub rep_mets: &'a TepMets,
}

pub fn mets_goc(v: &MetsGoc) -> Vec<u8> {
    let mut s = String::new();
    let gio = v.gio;
    mo_mets(&mut s, v.objid, v.label, v.mets_type, "");
    let _ = writeln!(s, "  <metsHdr CREATEDATE=\"{gio}\" LASTMODDATE=\"{gio}\" RECORDSTATUS=\"NEW\" csip:OAISPACKAGETYPE=\"SIP\">");
    s.push_str("    <agent ROLE=\"CREATOR\" TYPE=\"OTHER\" OTHERTYPE=\"SOFTWARE\">\n");
    let _ = writeln!(s, "      <name>{TEN_PHAN_MEM}</name>");
    let _ = writeln!(s, "      <note csip:NOTETYPE=\"IDENTIFICATIONCODE\">{}</note>", thoat(v.ma_phong));
    s.push_str("    </agent>\n");
    let _ = writeln!(s, "    <altRecordID TYPE=\"SUBMISSIONAGREEMENT\">{}</altRecordID>", thoat(v.file_code));
    s.push_str("  </metsHdr>\n");
    dmd_sec(&mut s, v.ead, gio);
    let _ = writeln!(s, "  <amdSec ID=\"{}\" />", uuid());
    let (grp_schema, grp_rep) = (uuid(), uuid());
    let _ = writeln!(s, "  <fileSec ID=\"{}\">", uuid());
    let _ = writeln!(s, "    <fileGrp ID=\"{grp_schema}\" USE=\"Schemas\">");
    for t in v.schemas {
        tep(&mut s, t, gio);
    }
    s.push_str("    </fileGrp>\n");
    let _ = writeln!(s, "    <fileGrp ID=\"{grp_rep}\" USE=\"Representations/rep1\">");
    tep(&mut s, v.rep_mets, gio);
    s.push_str("    </fileGrp>\n  </fileSec>\n");
    let _ = writeln!(s, "  <structMap ID=\"{}\" TYPE=\"PHYSICAL\" LABEL=\"CSIP\">", uuid());
    let _ = writeln!(s, "    <div ID=\"{}\" LABEL=\"{}\">", uuid(), thoat(v.objid));
    let _ = writeln!(s, "      <div ID=\"{}\" DMDID=\"{}\" LABEL=\"Metadata\" />", uuid(), v.ead.dmd_id);
    let _ = writeln!(s, "      <div ID=\"{}\" LABEL=\"Schemas\">\n        <fptr FILEID=\"{grp_schema}\" />\n      </div>", uuid());
    let _ = writeln!(
        s,
        "      <div ID=\"{}\" LABEL=\"Representations/rep1\">\n        <mptr xlink:type=\"simple\" xlink:href=\"{}\" xlink:title=\"{grp_rep}\" LOCTYPE=\"URL\" />\n      </div>",
        uuid(),
        thoat(&v.rep_mets.href)
    );
    s.push_str("    </div>\n  </structMap>\n</mets>\n");
    s.into_bytes()
}

/// Một văn bản trong METS rep1: metadata (`EAD_DOC_*.xml`) + file dữ liệu.
pub struct TaiLieuRep {
    pub md: MdRef,
    pub tep: TepMets,
}

pub struct MetsRep<'a> {
    pub mets_type: &'a str,
    pub gio: &'a str,
    pub nguoi_dong_goi: &'a str,
    pub ma_phong: &'a str,
    pub tai_lieu: &'a [TaiLieuRep],
}

pub fn mets_rep(v: &MetsRep) -> Vec<u8> {
    let mut s = String::new();
    let gio = v.gio;
    mo_mets(&mut s, "rep1", "", v.mets_type, "../../");
    let _ = writeln!(s, "  <metsHdr CREATEDATE=\"{gio}\" LASTMODDATE=\"{gio}\" RECORDSTATUS=\"NEW\" csip:OAISPACKAGETYPE=\"SIP\">");
    s.push_str("    <agent ROLE=\"CREATOR\" TYPE=\"INDIVIDUAL\" OTHERTYPE=\"\">\n");
    let _ = writeln!(s, "      <name>{}</name>", thoat(v.nguoi_dong_goi));
    let _ = writeln!(s, "      <note csip:NOTETYPE=\"IDENTIFICATIONCODE\">{}</note>", thoat(v.ma_phong));
    s.push_str("    </agent>\n  </metsHdr>\n");
    for t in v.tai_lieu {
        dmd_sec(&mut s, &t.md, gio);
    }
    let _ = writeln!(s, "  <amdSec ID=\"{}\" />", uuid());
    let grp_data = uuid();
    let _ = writeln!(s, "  <fileSec ID=\"{}\">", uuid());
    let _ = writeln!(s, "    <fileGrp ID=\"{grp_data}\" USE=\"Data\">");
    for t in v.tai_lieu {
        tep(&mut s, &t.tep, gio);
    }
    s.push_str("    </fileGrp>\n  </fileSec>\n");
    let _ = writeln!(s, "  <structMap ID=\"{}\" TYPE=\"PHYSICAL\" LABEL=\"CSIP\">", uuid());
    let _ = writeln!(s, "    <div ID=\"{}\" TYPE=\"ORIGINAL\" LABEL=\"rep1\">", uuid());
    let _ = writeln!(s, "      <div ID=\"{}\" LABEL=\"MetadataLink\">", uuid());
    for t in v.tai_lieu {
        let _ = writeln!(s, "        <div ID=\"{}\" DMDID=\"{}\" LABEL=\"MetadataLink/File\">\n          <fptr FILEID=\"{}\" />\n        </div>", uuid(), t.md.dmd_id, t.tep.id);
    }
    s.push_str("      </div>\n");
    let _ = writeln!(s, "      <div ID=\"{}\" LABEL=\"Data\">\n        <fptr FILEID=\"{grp_data}\" />\n      </div>", uuid());
    s.push_str("    </div>\n  </structMap>\n</mets>\n");
    s.into_bytes()
}

/// MIME theo đuôi file (như `GetMimeType` của bản web).
pub fn mime(ten: &str) -> &'static str {
    let duoi = ten.rsplit_once('.').map_or(String::new(), |(_, d)| d.to_ascii_lowercase());
    match duoi.as_str() {
        "pdf" => "application/pdf",
        "xml" => "application/xml",
        "txt" => "text/plain",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "tif" | "tiff" => "image/tiff",
        "mp3" => "audio/mpeg",
        "mp4" | "mpeg" | "mpg" => "video/mpeg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::super::chuan::TRUONG_TAI_LIEU_ROI_LE;
    use super::*;

    #[test]
    fn uuid_dung_dang_v4_viet_hoa() {
        let u = uuid();
        assert!(u.starts_with("uuid-"));
        let t = &u[5..];
        assert_eq!(t.len(), 36);
        assert_eq!(&t[14..15], "4");
        assert!(t.chars().all(|c| c == '-' || c.is_ascii_digit() || c.is_ascii_uppercase()));
        assert_ne!(uuid(), uuid());
        assert!(file_id().starts_with("ID-"));
    }

    #[test]
    fn gio_co_mili_giay_va_mui_gio() {
        let g = gio_hien_tai();
        // 2026-06-12T11:45:37.690+07:00
        assert_eq!(g.len(), 29, "{g}");
        assert_eq!(&g[19..20], ".");
        assert!(g[23..].starts_with('+') || g[23..].starts_with('-'));
    }

    #[test]
    fn simpledc_thoat_ky_tu_va_giu_truong_rong() {
        let v: Vec<String> = ["A&B", "<T>", "1", "", ""].map(String::from).to_vec();
        let x = String::from_utf8(simpledc(TRUONG_TAI_LIEU_ROI_LE, &v)).unwrap();
        assert!(x.contains("<fileCode>A&amp;B</fileCode>"));
        assert!(x.contains("<title>&lt;T&gt;</title>"));
        assert!(x.contains("<totalDoc />"));
        assert!(x.find("<fileCode>").unwrap() < x.find("<description").unwrap());
    }

    #[test]
    fn mets_rep_noi_metadata_voi_file() {
        let tl = TaiLieuRep {
            md: MdRef { dmd_id: "uuid-D".into(), md_ref_id: "uuid-M".into(), href: "metadata/descriptive/EAD_DOC_a.xml".into(), size: 10, checksum: "AB".into() },
            tep: TepMets { id: "ID-F".into(), mime: "application/pdf", size: 5, checksum: "CD".into(), href: "data/a.pdf".into() },
        };
        let x = String::from_utf8(mets_rep(&MetsRep { mets_type: "Mixed", gio: "g", nguoi_dong_goi: "cvlt", ma_phong: "P_X", tai_lieu: &[tl] })).unwrap();
        assert!(x.contains("OBJID=\"rep1\""));
        assert!(x.contains("DMDID=\"uuid-D\" LABEL=\"MetadataLink/File\">\n          <fptr FILEID=\"ID-F\" />"));
        assert!(x.contains("../../schemas/mets1_12.xsd"));
        assert!(x.contains(&format!("{NS_CSIP} ../../schemas/DILCISExtensionMETS.xsd")));
        assert!(x.contains("<amdSec ID=\"uuid-"));
    }
}
