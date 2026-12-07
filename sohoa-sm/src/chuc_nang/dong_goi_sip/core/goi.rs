//! Đóng một hồ sơ thành gói ZIP SIP và ghi báo cáo Excel.
//!
//! Cây trong ZIP (thư mục gốc = OBJID, như gói mẫu):
//! ```text
//! uuid-…/METS.xml
//! uuid-…/metadata/descriptive/EAD.xml
//! uuid-…/schemas/{mets1_12, xlink, DILCISExtensionMETS, DILCISExtensionSIPMETS, ead, ead_doc, ead_pic, ead_media}.xsd
//! uuid-…/representations/rep1/METS.xml
//! uuid-…/representations/rep1/metadata/descriptive/EAD_DOC_<docId>.xml
//! uuid-…/representations/rep1/data/<docId>.pdf
//! ```
//! Khác bản web: làm tại máy, đọc PDF theo luồng (băm SHA-256 trong lúc chép, không nạp cả file vào RAM), PDF lưu
//! không nén (PDF vốn đã nén, nén lại chỉ tốn thời gian), ghi ra `*.zip.tmp` rồi mới đổi tên nên không bao giờ để lại
//! gói dở; `schemas/ead.xsd` của gói tài liệu rời lẻ là bản 5 trường (bản web nhét nhầm bản 18 trường của hồ sơ).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

use super::chuan::{LoaiGoi, TRUONG_VAN_BAN};
use super::kiem_tra::HoSo;
use super::xml::{self, MdRef, TaiLieuRep, TepMets};

/// Tiền tố tên file báo cáo (bỏ qua khi quét Excel biên mục).
pub const TEN_BAO_CAO: &str = "bao_cao_dong_goi";

macro_rules! schema {
    ($ten:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sip/", $ten)).as_slice()
    };
}

/// Bộ schema nộp kèm gói (tên file trong `schemas/`, nội dung). `ead.xsd` tuỳ loại gói.
pub fn bo_schema(loai: LoaiGoi) -> [(&'static str, &'static [u8]); 8] {
    let ead = match loai {
        LoaiGoi::HoSo => schema!("ead.xsd"),
        LoaiGoi::TaiLieuRoiLe => schema!("ead_tailieu.xsd"),
    };
    [
        ("mets1_12.xsd", schema!("mets1_12.xsd")),
        ("xlink.xsd", schema!("xlink.xsd")),
        ("DILCISExtensionMETS.xsd", schema!("DILCISExtensionMETS.xsd")),
        ("DILCISExtensionSIPMETS.xsd", schema!("DILCISExtensionSIPMETS.xsd")),
        ("ead.xsd", ead),
        ("ead_doc.xsd", schema!("ead_doc.xsd")),
        ("ead_pic.xsd", schema!("ead_pic.xsd")),
        ("ead_media.xsd", schema!("ead_media.xsd")),
    ]
}

/// Cách đặt tên file ZIP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum CachDatTen {
    /// `uuid-….zip` — trùng tên thư mục gốc trong gói (như bản web).
    #[default]
    Objid,
    /// `<mã hồ sơ>.zip` — dễ tìm.
    MaHoSo,
    /// `0001_uuid-….zip` — số thứ tự theo lần đóng gói + OBJID.
    SttObjid,
}

impl CachDatTen {
    pub const TAT_CA: [CachDatTen; 3] = [CachDatTen::Objid, CachDatTen::MaHoSo, CachDatTen::SttObjid];

    pub fn ten(self) -> &'static str {
        match self {
            CachDatTen::Objid => "OBJID (uuid-….zip)",
            CachDatTen::MaHoSo => "Mã hồ sơ (H49….zip)",
            CachDatTen::SttObjid => "STT + OBJID (0001_uuid-….zip)",
        }
    }
}

/// Thông tin chung của lần đóng gói.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThongTinGoi {
    pub loai: LoaiGoi,
    pub ma_phong: String,
    pub nguoi_dong_goi: String,
    pub cach_dat_ten: CachDatTen,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KetQuaGoi {
    pub ma_ho_so: String,
    pub tieu_de: String,
    pub objid: String,
    pub zip: PathBuf,
    pub so_van_ban: usize,
    pub so_trang: usize,
    pub kich_thuoc: u64,
    pub sha256: String,
    pub canh_bao: usize,
}

/// Lỗi đóng gói: `Dung` = người dùng bấm dừng (không tính là lỗi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoiGoi {
    Dung,
    Loi(String),
}

impl From<std::io::Error> for LoiGoi {
    fn from(e: std::io::Error) -> Self {
        LoiGoi::Loi(e.to_string())
    }
}

impl From<zip::result::ZipError> for LoiGoi {
    fn from(e: zip::result::ZipError) -> Self {
        LoiGoi::Loi(e.to_string())
    }
}

/// Ký tự không dùng được trong tên file Windows → `_`.
fn ten_an_toan(s: &str) -> String {
    let r: String = s.trim().chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let r = r.trim_end_matches(['.', ' ']).to_string();
    if r.is_empty() { "ho_so".into() } else { r }
}

/// Đường dẫn ZIP chưa tồn tại: thêm ` (2)`, ` (3)`… nếu trùng (không bao giờ ghi đè gói đã có).
fn duong_dan_zip(thu_muc: &Path, goc: &str) -> PathBuf {
    let p = thu_muc.join(format!("{goc}.zip"));
    if !p.exists() {
        return p;
    }
    (2..).map(|i| thu_muc.join(format!("{goc} ({i}).zip"))).find(|p| !p.exists()).expect("vô hạn")
}

fn hex_hoa(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

pub fn sha256_hex(b: &[u8]) -> String {
    hex_hoa(&Sha256::digest(b))
}

const KHOI: usize = 1 << 20;

/// Đóng gói một hồ sơ. `stt` (từ 1) dùng cho cách đặt tên STT; `da_xu_ly` cộng dồn số byte đã đọc (tiến độ).
pub fn dong_goi(hs: &HoSo, stt: usize, tt: &ThongTinGoi, thu_muc_ra: &Path, dung: &AtomicBool, da_xu_ly: &AtomicU64) -> Result<KetQuaGoi, LoiGoi> {
    let objid = xml::uuid();
    let gio = xml::gio_hien_tai();
    let ten_zip = match tt.cach_dat_ten {
        CachDatTen::Objid => objid.clone(),
        CachDatTen::MaHoSo => ten_an_toan(&hs.ma),
        CachDatTen::SttObjid => format!("{stt:04}_{objid}"),
    };
    std::fs::create_dir_all(thu_muc_ra)?;
    let dich = duong_dan_zip(thu_muc_ra, &ten_zip);
    let mut ten_tam = dich.as_os_str().to_owned();
    ten_tam.push(".tmp");
    let tam = PathBuf::from(ten_tam);

    let kq = ghi_zip(hs, tt, &objid, &gio, &tam, dung, da_xu_ly);
    if let Err(e) = kq {
        let _ = std::fs::remove_file(&tam);
        return Err(e);
    }
    std::fs::rename(&tam, &dich).inspect_err(|_| {
        let _ = std::fs::remove_file(&tam);
    })?;

    // Băm cả file ZIP cho báo cáo (file vừa ghi thường còn trong bộ đệm hệ thống nên nhanh)
    let mut f = std::fs::File::open(&dich)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; KHOI];
    let mut kich_thuoc = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        kich_thuoc += n as u64;
    }
    Ok(KetQuaGoi {
        ma_ho_so: hs.ma.clone(),
        tieu_de: hs.tieu_de.clone(),
        objid,
        zip: dich,
        so_van_ban: hs.van_ban.len(),
        so_trang: hs.so_trang(),
        kich_thuoc,
        sha256: hex_hoa(&h.finalize()),
        canh_bao: hs.canh_bao.len() + hs.van_ban.iter().map(|v| v.canh_bao.len()).sum::<usize>(),
    })
}

fn ghi_zip(hs: &HoSo, tt: &ThongTinGoi, objid: &str, gio: &str, tam: &Path, dung: &AtomicBool, da_xu_ly: &AtomicU64) -> Result<(), LoiGoi> {
    let mut z = zip::ZipWriter::new(std::io::BufWriter::with_capacity(KHOI, std::fs::File::create(tam)?));
    let luu = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    let nen = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let goc = |p: &str| format!("{objid}/{p}");
    let ghi_xml = |z: &mut zip::ZipWriter<_>, duong_dan: &str, noi_dung: &[u8]| -> Result<(), LoiGoi> {
        z.start_file(goc(duong_dan), nen)?;
        z.write_all(noi_dung)?;
        Ok(())
    };

    // 1. Dữ liệu + metadata từng văn bản
    let mut tai_lieu: Vec<TaiLieuRep> = Vec::with_capacity(hs.van_ban.len());
    let mut buf = vec![0u8; KHOI];
    for vb in &hs.van_ban {
        let ten_data = format!("{}.pdf", vb.doc_id);
        z.start_file(goc(&format!("representations/rep1/data/{ten_data}")), luu)?;
        let mut f = std::fs::File::open(&vb.pdf).map_err(|e| LoiGoi::Loi(format!("{}: {e}", vb.ten_file())))?;
        let mut h = Sha256::new();
        let mut co = 0u64;
        loop {
            if dung.load(Ordering::Relaxed) {
                return Err(LoiGoi::Dung);
            }
            let n = f.read(&mut buf).map_err(|e| LoiGoi::Loi(format!("{}: {e}", vb.ten_file())))?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            z.write_all(&buf[..n])?;
            co += n as u64;
            da_xu_ly.fetch_add(n as u64, Ordering::Relaxed);
        }
        let gia_tri = vb.dong.as_ref().map(|d| d.gia_tri.clone()).unwrap_or_default();
        let ead = xml::simpledc(TRUONG_VAN_BAN, &gia_tri);
        let ten_ead = format!("EAD_DOC_{}.xml", vb.doc_id);
        ghi_xml(&mut z, &format!("representations/rep1/metadata/descriptive/{ten_ead}"), &ead)?;
        tai_lieu.push(TaiLieuRep {
            md: MdRef { dmd_id: xml::uuid(), md_ref_id: xml::uuid(), href: format!("metadata/descriptive/{ten_ead}"), size: ead.len() as u64, checksum: sha256_hex(&ead) },
            tep: TepMets { id: xml::file_id(), mime: xml::mime(&ten_data), size: co, checksum: hex_hoa(&h.finalize()), href: format!("data/{ten_data}") },
        });
    }

    // 2. METS rep1
    let mets_type = tt.loai.mets_type();
    let rep = xml::mets_rep(&xml::MetsRep { mets_type, gio, nguoi_dong_goi: &tt.nguoi_dong_goi, ma_phong: &tt.ma_phong, tai_lieu: &tai_lieu });
    ghi_xml(&mut z, "representations/rep1/METS.xml", &rep)?;

    // 3. EAD cấp gói
    let ead = xml::simpledc(tt.loai.truong(), &hs.dong.gia_tri);
    ghi_xml(&mut z, "metadata/descriptive/EAD.xml", &ead)?;

    // 4. Schemas
    let mut schemas = Vec::new();
    for (ten, nd) in bo_schema(tt.loai) {
        ghi_xml(&mut z, &format!("schemas/{ten}"), nd)?;
        schemas.push(TepMets { id: xml::file_id(), mime: "application/octet-stream", size: nd.len() as u64, checksum: sha256_hex(nd), href: format!("schemas/{ten}") });
    }

    // 5. METS gốc
    let ead_ref = MdRef { dmd_id: xml::uuid(), md_ref_id: xml::uuid(), href: "metadata/descriptive/EAD.xml".into(), size: ead.len() as u64, checksum: sha256_hex(&ead) };
    let rep_tep = TepMets { id: xml::file_id(), mime: "application/xml", size: rep.len() as u64, checksum: sha256_hex(&rep), href: "representations/rep1/METS.xml".into() };
    let mets = xml::mets_goc(&xml::MetsGoc {
        objid,
        label: &hs.tieu_de,
        mets_type,
        gio,
        ma_phong: &tt.ma_phong,
        file_code: hs.dong.lay(tt.loai.truong(), "fileCode"),
        ead: &ead_ref,
        schemas: &schemas,
        rep_mets: &rep_tep,
    });
    ghi_xml(&mut z, "METS.xml", &mets)?;

    let w = z.finish()?;
    let f = w.into_inner().map_err(|e| LoiGoi::Loi(e.error().to_string()))?;
    f.sync_all()?;
    Ok(())
}

// ---------------------------------------------------------------- Báo cáo

/// Ghi `bao_cao_dong_goi_<thời gian>.xlsx` vào thư mục kết quả. Trả đường dẫn.
pub fn ghi_bao_cao(thu_muc_ra: &Path, tt: &ThongTinGoi, ket_qua: &[KetQuaGoi], loi: &[(String, String)]) -> Result<PathBuf, String> {
    use rust_xlsxwriter::{Format, FormatBorder, Workbook};
    let e = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let p = thu_muc_ra.join(format!("{TEN_BAO_CAO}_{}.xlsx", chrono::Local::now().format("%Y%m%d_%H%M%S")));
    let mut wb = Workbook::new();
    let dam = Format::new().set_bold().set_background_color(0xE0F0FF).set_border(FormatBorder::Thin).set_text_wrap();
    let ws = wb.add_worksheet();
    ws.set_name("Đã đóng gói").map_err(e)?;
    let cot = ["STT", "Mã hồ sơ", "Tiêu đề", "OBJID", "File ZIP", "Số văn bản", "Số trang", "Dung lượng (byte)", "SHA-256 của ZIP", "Số cảnh báo"];
    let rong = [6.0, 26.0, 50.0, 42.0, 46.0, 10.0, 10.0, 16.0, 68.0, 10.0];
    for (c, (t, r)) in cot.iter().zip(rong).enumerate() {
        ws.write_string_with_format(0, c as u16, *t, &dam).map_err(e)?;
        ws.set_column_width(c as u16, r).map_err(e)?;
    }
    for (i, k) in ket_qua.iter().enumerate() {
        let r = i as u32 + 1;
        ws.write_number(r, 0, (i + 1) as f64).map_err(e)?;
        ws.write_string(r, 1, &k.ma_ho_so).map_err(e)?;
        ws.write_string(r, 2, &k.tieu_de).map_err(e)?;
        ws.write_string(r, 3, &k.objid).map_err(e)?;
        ws.write_string(r, 4, k.zip.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned())).map_err(e)?;
        ws.write_number(r, 5, k.so_van_ban as f64).map_err(e)?;
        ws.write_number(r, 6, k.so_trang as f64).map_err(e)?;
        ws.write_number(r, 7, k.kich_thuoc as f64).map_err(e)?;
        ws.write_string(r, 8, &k.sha256).map_err(e)?;
        ws.write_number(r, 9, k.canh_bao as f64).map_err(e)?;
    }
    ws.set_freeze_panes(1, 0).map_err(e)?;

    let ws = wb.add_worksheet();
    ws.set_name("Thông tin").map_err(e)?;
    let dong = [
        ("Loại gói", tt.loai.ten().to_string()),
        ("Mã phông", tt.ma_phong.clone()),
        ("Người đóng gói", tt.nguoi_dong_goi.clone()),
        ("Thời gian", chrono::Local::now().format("%d/%m/%Y %H:%M:%S").to_string()),
        ("Phần mềm", format!("{} {}", xml::TEN_PHAN_MEM, env!("CARGO_PKG_VERSION"))),
        ("Số gói đã đóng", ket_qua.len().to_string()),
        ("Số hồ sơ lỗi", loi.len().to_string()),
    ];
    ws.set_column_width(0, 20).map_err(e)?;
    ws.set_column_width(1, 60).map_err(e)?;
    for (i, (k, v)) in dong.iter().enumerate() {
        ws.write_string_with_format(i as u32, 0, *k, &dam).map_err(e)?;
        ws.write_string(i as u32, 1, v).map_err(e)?;
    }

    if !loi.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name("Không đóng được").map_err(e)?;
        ws.write_string_with_format(0, 0, "Mã hồ sơ", &dam).map_err(e)?;
        ws.write_string_with_format(0, 1, "Lý do", &dam).map_err(e)?;
        ws.set_column_width(0, 26).map_err(e)?;
        ws.set_column_width(1, 90).map_err(e)?;
        for (i, (m, l)) in loi.iter().enumerate() {
            ws.write_string(i as u32 + 1, 0, m).map_err(e)?;
            ws.write_string(i as u32 + 1, 1, l).map_err(e)?;
        }
    }
    wb.save(&p).map_err(|er| format!("không ghi được báo cáo {}: {er}", p.display()))?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_zip_an_toan_va_khong_ghi_de() {
        assert_eq!(ten_an_toan("H49/64:33?"), "H49_64_33_");
        assert_eq!(ten_an_toan(" . "), "ho_so");
        let d = std::env::temp_dir().join(format!("sip_ten_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("A.zip"), b"x").unwrap();
        assert_eq!(duong_dan_zip(&d, "A"), d.join("A (2).zip"));
        assert_eq!(duong_dan_zip(&d, "B"), d.join("B.zip"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn schema_tai_lieu_la_ban_5_truong() {
        let hs = bo_schema(LoaiGoi::HoSo);
        let tl = bo_schema(LoaiGoi::TaiLieuRoiLe);
        let ead = |b: &[(&str, &[u8])]| String::from_utf8(b.iter().find(|(t, _)| *t == "ead.xsd").unwrap().1.to_vec()).unwrap();
        assert!(ead(&hs).contains("numberOfPaper"));
        assert!(!ead(&tl).contains("numberOfPaper"));
        assert!(ead(&tl).contains("\"source\""));
    }
}
