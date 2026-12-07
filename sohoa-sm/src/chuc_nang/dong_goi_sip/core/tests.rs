//! Test trọn luồng: thư mục PDF + Excel biên mục → quét → đóng gói → mở ZIP kiểm cấu trúc và mã băm.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};

use super::chuan::{LoaiGoi, TRUONG_HO_SO, TRUONG_VAN_BAN};
use super::goi::{self, CachDatTen, ThongTinGoi};
use super::kiem_tra::{self, MucDo, TienDoQuet};

fn thu_muc_tam(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sip_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Một sheet mẫu: (tên, dòng tiêu đề, các dòng dữ liệu).
type SheetMau<'a> = (&'a str, Vec<&'a str>, Vec<Vec<&'a str>>);

/// Ghi Excel: mỗi sheet = (tên, tiêu đề, các dòng).
fn ghi_excel(p: &Path, sheets: &[SheetMau]) {
    let mut wb = rust_xlsxwriter::Workbook::new();
    for (ten, td, dong) in sheets {
        let ws = wb.add_worksheet();
        ws.set_name(*ten).unwrap();
        for (c, t) in td.iter().enumerate() {
            ws.write_string(0, c as u16, *t).unwrap();
        }
        for (r, d) in dong.iter().enumerate() {
            for (c, v) in d.iter().enumerate() {
                ws.write_string(r as u32 + 1, c as u16, *v).unwrap();
            }
        }
    }
    wb.save(p).unwrap();
}

fn tieu_de(truong: &[super::chuan::Truong]) -> Vec<&'static str> {
    truong.iter().map(|t| t.ten).collect()
}

fn dong<'a>(truong: &[super::chuan::Truong], cap: &[(&str, &'a str)]) -> Vec<&'a str> {
    truong.iter().map(|t| cap.iter().find(|(k, _)| *k == t.khoa).map_or("", |(_, v)| *v)).collect()
}

pub(crate) fn dung_mau(goc: &Path) {
    let hs = goc.join("HS 160");
    std::fs::create_dir_all(&hs).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&hs.join("H49.2001.160.1.pdf"), 2);
    crate::chung::thu_nghiem::tao_pdf(&hs.join("H49.2001.160.2.pdf"), 1);
    crate::chung::thu_nghiem::tao_pdf(&hs.join("KHAC.pdf"), 1);
    let ho_so = dong(
        TRUONG_HO_SO,
        &[
            ("fileCode", "H49.2001.160"),
            ("title", "Hồ sơ về việc A & B"),
            ("maintenance", "01: Vĩnh viễn"),
            ("mode", "01"),
            ("language", "01"),
            ("startDate", "01/01/2001"),
            ("endDate", "31/12/2001"),
            ("totalDoc", "2"),
            ("numberOfPaper", "3"),
            ("numberOfPage", "3"),
            ("riskRecovery", "0"),
        ],
    );
    let vb = |id: &'static str, dc: &'static str, trang: &'static str| {
        dong(
            TRUONG_VAN_BAN,
            &[
                ("docId", id),
                ("docCode", dc),
                ("maintenance", "01"),
                ("typeName", "22: Công văn"),
                ("issuedDate", "02/03/2001"),
                ("organName", "UBND tỉnh"),
                ("subject", "Về việc <thử>"),
                ("language", "01"),
                ("numberOfPage", trang),
                ("mode", "01"),
                ("riskRecovery", "0"),
            ],
        )
    };
    ghi_excel(
        &hs.join("bien_muc.xlsx"),
        &[
            ("Hồ sơ", tieu_de(TRUONG_HO_SO), vec![ho_so]),
            ("Văn bản", tieu_de(TRUONG_VAN_BAN), vec![vb("H49.2001.160.1", "H49.2001.160.0000001", "2"), vb("H49.2001.160.2", "H49.2001.160.0000002", "5")]),
        ],
    );
}

#[test]
fn quet_ghep_ho_so_va_bao_loi_canh_bao() {
    let goc = thu_muc_tam("quet");
    dung_mau(&goc);
    let kq = kiem_tra::quet(&goc, LoaiGoi::HoSo, None, &AtomicBool::new(false), &TienDoQuet::default());
    assert!(kq.loi_chung.is_empty(), "{:?}", kq.loi_chung);
    assert_eq!(kq.ho_so.len(), 1);
    let hs = &kq.ho_so[0];
    assert_eq!(hs.ma, "H49.2001.160");
    assert!(hs.loi.is_empty(), "{:?}", hs.loi);
    assert_eq!(hs.van_ban.len(), 2);
    assert_eq!(hs.so_trang(), 3);
    assert!(hs.van_ban.iter().all(|v| v.loi.is_empty()), "{:?}", hs.van_ban.iter().map(|v| &v.loi).collect::<Vec<_>>());
    assert_eq!(hs.muc_do(), MucDo::CanhBao, "chưa ký / không PDF/A → cảnh báo, không phải lỗi");
    assert!(hs.van_ban[1].canh_bao.iter().any(|c| c.contains("Excel ghi 5 trang")));
    // Giá trị đã chuẩn hoá (tách mã)
    assert_eq!(hs.dong.lay(TRUONG_HO_SO, "maintenance"), "01");
    assert_eq!(hs.van_ban[0].dong.as_ref().unwrap().lay(TRUONG_VAN_BAN, "typeName"), "22");
    // File lạc
    assert_eq!(kq.le.len(), 1);
    assert!(kq.le[0].loi[0].contains("không khớp mã hồ sơ"));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn van_ban_khong_co_dong_excel_la_loi() {
    let goc = thu_muc_tam("thieu_dong");
    dung_mau(&goc);
    crate::chung::thu_nghiem::tao_pdf(&goc.join("HS 160").join("H49.2001.160.3.pdf"), 1);
    let kq = kiem_tra::quet(&goc, LoaiGoi::HoSo, None, &AtomicBool::new(false), &TienDoQuet::default());
    let hs = &kq.ho_so[0];
    assert_eq!(hs.muc_do(), MucDo::Loi);
    let v3 = hs.van_ban.iter().find(|v| v.doc_id.ends_with(".3")).unwrap();
    assert!(v3.loi.iter().any(|l| l.contains("Không có dòng nào")));
    assert!(hs.loi.iter().any(|c| c.contains("tổng số tài liệu 2")));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn thieu_van_ban_so_voi_excel_la_loi() {
    let goc = thu_muc_tam("thieu_pdf");
    dung_mau(&goc);
    std::fs::remove_file(goc.join("HS 160").join("H49.2001.160.2.pdf")).unwrap();
    let kq = kiem_tra::quet(&goc, LoaiGoi::HoSo, None, &AtomicBool::new(false), &TienDoQuet::default());
    let hs = &kq.ho_so[0];
    assert_eq!(hs.muc_do(), MucDo::Loi, "thiếu văn bản so với Excel bị chặn");
    assert!(hs.loi.iter().any(|c| c.contains("có trong Excel nhưng không có file PDF")), "{:?}", hs.loi);
    assert!(hs.loi.iter().any(|c| c.contains("tổng số tài liệu 2")), "{:?}", hs.loi);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn dong_goi_dung_cau_truc_va_ma_bam() {
    let goc = thu_muc_tam("goi");
    dung_mau(&goc);
    let kq = kiem_tra::quet(&goc, LoaiGoi::HoSo, None, &AtomicBool::new(false), &TienDoQuet::default());
    let hs = &kq.ho_so[0];
    let ra = goc.join("ra");
    let tt = ThongTinGoi { loai: LoaiGoi::HoSo, ma_phong: "P_KHCN".into(), nguoi_dong_goi: "cvlt".into(), cach_dat_ten: CachDatTen::MaHoSo };
    let k = goi::dong_goi(hs, 1, &tt, &ra, &AtomicBool::new(false), &AtomicU64::new(0)).unwrap();
    assert_eq!(k.zip, ra.join("H49.2001.160.zip"));
    assert!(!ra.join("H49.2001.160.zip.tmp").exists());
    assert_eq!(k.sha256, goi::sha256_hex(&std::fs::read(&k.zip).unwrap()));

    let mut z = zip::ZipArchive::new(std::fs::File::open(&k.zip).unwrap()).unwrap();
    let ten: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
    let o = &k.objid;
    for can in [
        format!("{o}/METS.xml"),
        format!("{o}/metadata/descriptive/EAD.xml"),
        format!("{o}/schemas/mets1_12.xsd"),
        format!("{o}/schemas/ead.xsd"),
        format!("{o}/schemas/ead_doc.xsd"),
        format!("{o}/representations/rep1/METS.xml"),
        format!("{o}/representations/rep1/data/H49.2001.160.1.pdf"),
        format!("{o}/representations/rep1/metadata/descriptive/EAD_DOC_H49.2001.160.2.xml"),
    ] {
        assert!(ten.contains(&can), "thiếu {can} trong {ten:?}");
    }
    assert_eq!(ten.iter().filter(|t| t.contains("/schemas/")).count(), 8);
    let doc = |z: &mut zip::ZipArchive<std::fs::File>, t: &str| {
        let mut s = String::new();
        z.by_name(t).unwrap().read_to_string(&mut s).unwrap();
        s
    };
    let mets = doc(&mut z, &format!("{o}/METS.xml"));
    assert!(mets.contains(&format!("OBJID=\"{o}\"")));
    assert!(mets.contains("LABEL=\"Hồ sơ về việc A &amp; B\""));
    assert!(mets.contains("<altRecordID TYPE=\"SUBMISSIONAGREEMENT\">H49.2001.160</altRecordID>"));
    assert!(mets.contains("<note csip:NOTETYPE=\"IDENTIFICATIONCODE\">P_KHCN</note>"));
    // Mã băm EAD.xml trong METS gốc khớp nội dung thật
    let ead = doc(&mut z, &format!("{o}/metadata/descriptive/EAD.xml"));
    assert!(mets.contains(&format!("CHECKSUM=\"{}\"", goi::sha256_hex(ead.as_bytes()))));
    assert!(ead.contains("<maintenance>01</maintenance>"));
    let rep = doc(&mut z, &format!("{o}/representations/rep1/METS.xml"));
    let pdf = std::fs::read(goc.join("HS 160").join("H49.2001.160.1.pdf")).unwrap();
    assert!(rep.contains(&format!("CHECKSUM=\"{}\"", goi::sha256_hex(&pdf))), "mã băm PDF trong METS rep1");
    assert!(rep.contains("<name>cvlt</name>"));
    assert_eq!(rep.matches("LABEL=\"MetadataLink/File\"").count(), 2);
    let ead_doc = doc(&mut z, &format!("{o}/representations/rep1/metadata/descriptive/EAD_DOC_H49.2001.160.1.xml"));
    assert!(ead_doc.contains("<subject>Về việc &lt;thử&gt;</subject>"));
    // PDF không nén
    assert_eq!(z.by_name(&format!("{o}/representations/rep1/data/H49.2001.160.1.pdf")).unwrap().compression(), zip::CompressionMethod::Stored);

    // Đóng lần nữa không ghi đè
    let k2 = goi::dong_goi(hs, 1, &tt, &ra, &AtomicBool::new(false), &AtomicU64::new(0)).unwrap();
    assert_eq!(k2.zip, ra.join("H49.2001.160 (2).zip"));
    let bc = goi::ghi_bao_cao(&ra, &tt, &[k, k2], &[]).unwrap();
    assert!(bc.exists());

    // Quét lại thư mục gốc, bỏ qua thư mục kết quả: không đọc nhầm báo cáo / không lẫn file
    let kq2 = kiem_tra::quet(&goc, LoaiGoi::HoSo, Some(&ra), &AtomicBool::new(false), &TienDoQuet::default());
    assert!(kq2.loi_chung.is_empty(), "{:?}", kq2.loi_chung);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn dung_giua_chung_khong_de_lai_file_do() {
    let goc = thu_muc_tam("dung");
    dung_mau(&goc);
    let kq = kiem_tra::quet(&goc, LoaiGoi::HoSo, None, &AtomicBool::new(false), &TienDoQuet::default());
    let ra = goc.join("ra");
    let tt = ThongTinGoi { loai: LoaiGoi::HoSo, ma_phong: "P".into(), nguoi_dong_goi: "a".into(), cach_dat_ten: CachDatTen::Objid };
    let r = goi::dong_goi(&kq.ho_so[0], 1, &tt, &ra, &AtomicBool::new(true), &AtomicU64::new(0));
    assert_eq!(r.unwrap_err(), goi::LoiGoi::Dung);
    assert_eq!(std::fs::read_dir(&ra).unwrap().count(), 0, "không còn file tạm");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn tai_lieu_roi_le_mot_dong_nhan_moi_van_ban() {
    let goc = thu_muc_tam("roi_le");
    crate::chung::thu_nghiem::tao_pdf(&goc.join("VB001.pdf"), 1);
    crate::chung::thu_nghiem::tao_pdf(&goc.join("VB002.pdf"), 1);
    let tl = super::chuan::TRUONG_TAI_LIEU_ROI_LE;
    let g = dong(tl, &[("fileCode", "H49.2024.01.0000001"), ("title", "Lô văn bản đến"), ("source", "1"), ("totalDoc", "2")]);
    let vb = |id: &'static str| {
        dong(
            TRUONG_VAN_BAN,
            &[("docId", id), ("docCode", "X.0000001"), ("maintenance", "01"), ("typeName", "22"), ("issuedDate", "02/03/2024"), ("organName", "A"), ("subject", "B"), ("language", "01"), ("numberOfPage", "1"), ("mode", "01"), ("riskRecovery", "0")],
        )
    };
    ghi_excel(&goc.join("bm.xlsx"), &[("Tài liệu rời lẻ", tieu_de(tl), vec![g]), ("Văn bản", tieu_de(TRUONG_VAN_BAN), vec![vb("VB001"), vb("VB002")])]);
    let kq = kiem_tra::quet(&goc, LoaiGoi::TaiLieuRoiLe, None, &AtomicBool::new(false), &TienDoQuet::default());
    assert!(kq.le.is_empty(), "{:?}", kq.le.iter().map(|v| &v.loi).collect::<Vec<_>>());
    assert_eq!(kq.ho_so.len(), 1);
    assert_eq!(kq.ho_so[0].van_ban.len(), 2);
    assert!(kq.ho_so[0].van_ban.iter().all(|v| v.loi.is_empty()), "docCode không phải theo mã gói ở SIP_tailieu");
    let _ = std::fs::remove_dir_all(&goc);
}
