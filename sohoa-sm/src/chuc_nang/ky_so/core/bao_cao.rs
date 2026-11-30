//! Báo cáo kiểm tra chữ ký (PDF A4, nhiều trang) dựng bằng `pdf-writer`: font Times New Roman của máy, nhúng subset
//! đúng các ký tự có trong báo cáo (cùng bộ nhúng font với khối chữ ký). Không dùng WebView.
//!
//! Báo cáo chỉ chứa đường dẫn **tương đối** do bên gọi đưa vào (`KetQuaFile::ten`, `DauBaoCao::pham_vi`).

use pdf_writer::{Content, Finish, Name, Rect as PdfRect, Ref, Str};

use crate::chuc_nang::ky_so::core::hang_so::appearance as ap;
use crate::chuc_nang::ky_so::core::kiem_tra::{CheckState, PdfReport, RevocationStatus, SignatureKind, SignatureReport, Verdict};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::{embed_font, single, Alloc, FontData, NewObject};

const RONG: f64 = 595.0;
const CAO: f64 = 842.0;
const LE: f64 = 50.0;
const LE_DUOI: f64 = 56.0;
const LE_TREN: f64 = 56.0;
const CAO_DONG: f64 = 1.38;

/// Nhóm kết luận hiển thị (bốn nhãn tóm tắt của màn Kiểm tra chữ ký).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NhomKq {
    HopLe,
    KhongHopLe,
    ChuaXacDinh,
    KhongCoChuKy,
}

impl NhomKq {
    pub const TAT_CA: [NhomKq; 4] = [NhomKq::HopLe, NhomKq::KhongHopLe, NhomKq::ChuaXacDinh, NhomKq::KhongCoChuKy];

    pub fn ten(self) -> &'static str {
        match self {
            NhomKq::HopLe => "Hợp lệ",
            NhomKq::KhongHopLe => "Không hợp lệ",
            NhomKq::ChuaXacDinh => "Chưa xác định",
            NhomKq::KhongCoChuKy => "Không có chữ ký",
        }
    }

    fn mau(self) -> [f32; 3] {
        match self {
            NhomKq::HopLe => [0.09, 0.50, 0.24],
            NhomKq::KhongHopLe => [0.78, 0.12, 0.12],
            NhomKq::ChuaXacDinh => [0.71, 0.33, 0.04],
            NhomKq::KhongCoChuKy => [0.42, 0.45, 0.50],
        }
    }
}

/// Nhóm của một kết luận. Chưa kiểm được thu hồi vẫn là hợp lệ (không phải lỗi).
pub fn nhom_cua(v: Verdict) -> NhomKq {
    match v {
        Verdict::ValidTrusted | Verdict::RevocationUnknown => NhomKq::HopLe,
        Verdict::Unsigned => NhomKq::KhongCoChuKy,
        Verdict::NotApplicable | Verdict::TimeMismatch | Verdict::NoTimestamp | Verdict::UntrustedTsa | Verdict::Unsupported => NhomKq::ChuaXacDinh,
        Verdict::UntrustedSigner | Verdict::ModifiedAfterSigning | Verdict::InvalidSignature => NhomKq::KhongHopLe,
    }
}

/// Kết quả một file: file không đọc được là "không hợp lệ".
pub fn nhom_file(kq: &std::result::Result<PdfReport, String>) -> NhomKq {
    kq.as_ref().map_or(NhomKq::KhongHopLe, |r| nhom_cua(r.verdict))
}

/// Kết quả kiểm tra một file.
#[derive(Debug, Clone)]
pub struct KetQuaFile {
    /// Đường dẫn tương đối so với thư mục đã kiểm.
    pub ten: String,
    pub ket_qua: std::result::Result<PdfReport, String>,
}

/// Phần đầu của báo cáo.
#[derive(Debug, Clone)]
pub struct DauBaoCao {
    pub thoi_diem: String,
    pub may: String,
    pub phien_ban: String,
    /// Thư mục hoặc file đã kiểm: chỉ tên cuối, không đường dẫn tuyệt đối.
    pub pham_vi: String,
    pub kiem_thu_hoi: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Co {
    TieuDe,
    Muc,
    Thuong,
}

impl Co {
    fn pt(self) -> f64 {
        match self {
            Co::TieuDe => 17.0,
            Co::Muc => 12.0,
            Co::Thuong => 10.0,
        }
    }
}

struct Chu {
    noi_dung: String,
    x: f64,
    y: f64,
    co: f64,
    mau: [f32; 3],
}

#[derive(Default)]
struct TrangNhap {
    chu: Vec<Chu>,
    /// Đường kẻ ngang: (y, x1, x2, độ do_day).
    vach: Vec<(f64, f64, f64, f64)>,
}

struct BoCuc<'a> {
    font: &'a FontData,
    trang: Vec<TrangNhap>,
    y: f64,
}

impl<'a> BoCuc<'a> {
    fn moi(font: &'a FontData) -> Self {
        Self { font, trang: vec![TrangNhap::default()], y: CAO - LE_TREN }
    }

    fn do_rong(&self, s: &str, co: f64) -> Result<f64> {
        Ok(self.font.measure(&[s.to_owned()], co)?.0)
    }

    /// Ngắt dòng theo từ cho vừa `rong`; từ dài hơn một dòng thì cắt theo ký tự.
    fn ngat(&self, s: &str, co: f64, rong: f64) -> Result<Vec<String>> {
        let cach = self.do_rong(" ", co)?;
        let mut dong: Vec<String> = Vec::new();
        let (mut hien, mut w) = (String::new(), 0.0_f64);
        for tu in s.split_whitespace() {
            let mut tu = tu.to_owned();
            loop {
                let wt = self.do_rong(&tu, co)?;
                if wt <= rong {
                    let them = if hien.is_empty() { wt } else { cach + wt };
                    if w + them > rong && !hien.is_empty() {
                        dong.push(std::mem::take(&mut hien));
                        hien = tu;
                        w = wt;
                    } else {
                        if !hien.is_empty() {
                            hien.push(' ');
                        }
                        hien.push_str(&tu);
                        w += them;
                    }
                    break;
                }
                // Cắt từ quá dài
                let mut cat = String::new();
                for c in tu.chars() {
                    cat.push(c);
                    if self.do_rong(&cat, co)? > rong && cat.chars().count() > 1 {
                        cat.pop();
                        break;
                    }
                }
                if !hien.is_empty() {
                    dong.push(std::mem::take(&mut hien));
                }
                let con: String = tu.chars().skip(cat.chars().count()).collect();
                dong.push(cat);
                if con.is_empty() {
                    w = 0.0;
                    break;
                }
                tu = con;
            }
        }
        if !hien.is_empty() {
            dong.push(hien);
        }
        if dong.is_empty() {
            dong.push(String::new());
        }
        Ok(dong)
    }

    fn sang_trang_neu_can(&mut self, cao: f64) {
        if self.y - cao < LE_DUOI {
            self.trang.push(TrangNhap::default());
            self.y = CAO - LE_TREN;
        }
    }

    fn khoang(&mut self, pt: f64) {
        self.y -= pt;
    }

    fn vach(&mut self) {
        self.sang_trang_neu_can(4.0);
        let y = self.y;
        if let Some(t) = self.trang.last_mut() {
            t.vach.push((y, LE, RONG - LE, 0.5));
        }
        self.y -= 4.0;
    }

    /// Một đoạn chữ, thụt vào `thut` pt; `phai` = chữ căn phải trên dòng đầu (cột kết luận).
    fn dong(&mut self, s: &str, co: Co, mau: [f32; 3], thut: f64, phai: Option<(&str, [f32; 3])>) -> Result<()> {
        let pt = co.pt();
        let rong_phai = match phai {
            Some((p, _)) => self.do_rong(p, pt)? + 12.0,
            None => 0.0,
        };
        let rong = RONG - 2.0 * LE - thut - rong_phai;
        let cao = pt * CAO_DONG;
        for (i, d) in self.ngat(s, pt, rong)?.into_iter().enumerate() {
            self.sang_trang_neu_can(cao);
            self.y -= cao;
            let y = self.y;
            let phai_dong = if i == 0 { phai } else { None };
            let x_phai = match phai_dong {
                Some((p, _)) => Some(RONG - LE - self.do_rong(p, pt)?),
                None => None,
            };
            if let Some(t) = self.trang.last_mut() {
                t.chu.push(Chu { noi_dung: d, x: LE + thut, y, co: pt, mau });
                if let (Some((p, mp)), Some(x)) = (phai_dong, x_phai) {
                    t.chu.push(Chu { noi_dung: p.to_owned(), x, y, co: pt, mau: mp });
                }
            }
        }
        Ok(())
    }
}

const DEN: [f32; 3] = [0.12, 0.14, 0.16];
const XAM: [f32; 3] = [0.42, 0.45, 0.50];

fn trang_thai(s: CheckState) -> &'static str {
    match s {
        CheckState::Ok => "Đạt",
        CheckState::Warn => "Cảnh báo",
        CheckState::Fail => "Không đạt",
        CheckState::Unknown => "Không kiểm được",
    }
}

fn thu_hoi_chu(s: &SignatureReport) -> String {
    let nguon = if s.revocation_embedded { " (dữ liệu nhúng trong file)" } else { "" };
    match s.revocation {
        RevocationStatus::NotChecked => "Chưa kiểm tra thu hồi (không bắt buộc, không phải lỗi).".to_owned(),
        RevocationStatus::Good => format!("Chứng thư chưa bị thu hồi{nguon}."),
        RevocationStatus::RevokedAfterSigning => format!("Chứng thư bị thu hồi sau thời điểm ký{} — chữ ký vẫn hợp lệ.", s.revoked_at.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()),
        RevocationStatus::Revoked => format!("Chứng thư đã bị thu hồi{}.", s.revoked_at.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()),
        RevocationStatus::Unknown => "Chưa kiểm tra được thu hồi (không tải được danh sách thu hồi); không phải lỗi.".to_owned(),
    }
}

fn them_chu_ky(b: &mut BoCuc, i: usize, n: usize, s: &SignatureReport) -> Result<()> {
    let nhom = nhom_cua(s.verdict);
    let ten = match s.kind {
        SignatureKind::DocTimestamp => "Dấu thời gian tài liệu".to_owned(),
        SignatureKind::Signature => s.signed_by.clone().unwrap_or_else(|| "(không rõ người ký)".into()),
    };
    b.khoang(3.0);
    b.dong(&format!("Chữ ký {}/{n} — {ten}", i + 1), Co::Thuong, DEN, 12.0, Some((s.verdict.label(), nhom.mau())))?;
    let kv = |k: &str, v: Option<&str>| v.filter(|v| !v.is_empty()).map(|v| format!("{k}: {v}"));
    let nguon_gio = match (&s.timestamp_authority, s.has_timestamp) {
        (Some(t), true) => format!("dấu thời gian của {t}"),
        (None, true) => "dấu thời gian".to_owned(),
        _ => "giờ tự khai của người ký (không chứng minh được)".to_owned(),
    };
    let dong: Vec<Option<String>> = vec![
        kv("Đơn vị", s.organization.as_deref()),
        kv("Đơn vị cấp chứng thư", s.issuer.as_deref()),
        kv("Thời điểm ký", s.display_time.as_deref()).map(|d| format!("{d} — nguồn: {nguon_gio}")),
        kv("Hiệu lực chứng thư", s.cert_valid_from.as_deref().zip(s.cert_valid_to.as_deref()).map(|(a, c)| format!("{a} đến {c}")).as_deref()),
        kv("Chuỗi chứng thực", s.signer_root.as_deref().map(|r| format!("đến {r}")).as_deref()),
        Some(format!("Phạm vi: {}", if s.covers_whole_file { "chữ ký phủ toàn bộ file" } else { "file có bản cập nhật sau chữ ký này" })),
        Some(format!("Kiểu: {}{}", s.sub_filter, if s.long_term { " · có dữ liệu kiểm tra dài hạn (B-LT)" } else { "" })),
        s.page.map(|p| format!("Hiển thị trên trang {p}")),
    ];
    for d in dong.into_iter().flatten() {
        b.dong(&d, Co::Thuong, DEN, 24.0, None)?;
    }
    for c in &s.checks {
        let mau = match c.state {
            CheckState::Ok => NhomKq::HopLe.mau(),
            CheckState::Warn | CheckState::Unknown => NhomKq::ChuaXacDinh.mau(),
            CheckState::Fail => NhomKq::KhongHopLe.mau(),
        };
        b.dong(&format!("• {}: {} — {}", c.label, trang_thai(c.state), c.detail), Co::Thuong, mau, 24.0, None)?;
    }
    b.dong(&format!("Thu hồi: {}", thu_hoi_chu(s)), Co::Thuong, DEN, 24.0, None)?;
    if let Some(r) = &s.reason {
        b.dong(&format!("Lý do: {r}"), Co::Thuong, NhomKq::KhongHopLe.mau(), 24.0, None)?;
    }
    for w in &s.warnings {
        b.dong(&format!("Lưu ý: {w}"), Co::Thuong, NhomKq::ChuaXacDinh.mau(), 24.0, None)?;
    }
    Ok(())
}

/// Dựng báo cáo PDF.
pub fn dung_bao_cao(dau: &DauBaoCao, ds: &[KetQuaFile]) -> Result<Vec<u8>> {
    let font = FontData::load(ap::DEFAULT_FONT_FAMILY)?;
    let mut b = BoCuc::moi(&font);
    b.dong("BÁO CÁO KIỂM TRA CHỮ KÝ SỐ", Co::TieuDe, DEN, 0.0, None)?;
    b.khoang(4.0);
    b.dong(&format!("Thời điểm kiểm tra: {}", dau.thoi_diem), Co::Thuong, DEN, 0.0, None)?;
    b.dong(&format!("Phạm vi: {}", dau.pham_vi), Co::Thuong, DEN, 0.0, None)?;
    b.dong(&format!("Máy kiểm tra: {} · {}", dau.may, dau.phien_ban), Co::Thuong, DEN, 0.0, None)?;
    b.dong(&format!("Kiểm tra thu hồi chứng thư: {}", if dau.kiem_thu_hoi { "có" } else { "không (chỉ dữ liệu nhúng trong file)" }), Co::Thuong, DEN, 0.0, None)?;
    b.khoang(6.0);
    let dem = |g: NhomKq| ds.iter().filter(|k| nhom_file(&k.ket_qua) == g).count();
    b.dong(
        &format!("Tổng {} file: {} hợp lệ · {} không hợp lệ · {} chưa xác định · {} không có chữ ký", ds.len(), dem(NhomKq::HopLe), dem(NhomKq::KhongHopLe), dem(NhomKq::ChuaXacDinh), dem(NhomKq::KhongCoChuKy)),
        Co::Muc,
        DEN,
        0.0,
        None,
    )?;
    b.vach();
    b.khoang(2.0);
    b.dong("Danh sách file", Co::Muc, DEN, 0.0, None)?;
    for (i, k) in ds.iter().enumerate() {
        let g = nhom_file(&k.ket_qua);
        let so_ky = k.ket_qua.as_ref().map_or(0, |r| r.signatures.len());
        b.dong(&format!("{}. {} ({} chữ ký)", i + 1, k.ten, so_ky), Co::Thuong, DEN, 0.0, Some((g.ten(), g.mau())))?;
    }
    b.khoang(8.0);
    b.vach();
    b.dong("Chi tiết từng file", Co::Muc, DEN, 0.0, None)?;
    for (i, k) in ds.iter().enumerate() {
        b.khoang(8.0);
        let g = nhom_file(&k.ket_qua);
        b.dong(&format!("{}. {}", i + 1, k.ten), Co::Muc, DEN, 0.0, Some((g.ten(), g.mau())))?;
        match &k.ket_qua {
            Err(e) => b.dong(&format!("Không đọc được file: {e}"), Co::Thuong, NhomKq::KhongHopLe.mau(), 12.0, None)?,
            Ok(r) if r.signatures.is_empty() => b.dong("Văn bản không có chữ ký số nào.", Co::Thuong, XAM, 12.0, None)?,
            Ok(r) => {
                b.dong(&format!("Kết luận chung: {}", r.verdict.label()), Co::Thuong, nhom_cua(r.verdict).mau(), 12.0, None)?;
                for (j, s) in r.signatures.iter().enumerate() {
                    them_chu_ky(&mut b, j, r.signatures.len(), s)?;
                }
            }
        }
    }
    viet_pdf(b.trang, &font)
}

fn viet_pdf(mut trang: Vec<TrangNhap>, font: &FontData) -> Result<Vec<u8>> {
    // Chân trang: số trang
    let tong = trang.len();
    for (i, t) in trang.iter_mut().enumerate() {
        let s = format!("Trang {}/{tong}", i + 1);
        t.chu.push(Chu { noi_dung: s, x: RONG / 2.0 - 24.0, y: 30.0, co: 9.0, mau: XAM });
    }
    let chu_tat_ca: Vec<String> = trang.iter().flat_map(|t| t.chu.iter().map(|c| c.noi_dung.clone())).collect();
    let mut alloc = Alloc(3);
    // Cỡ 1 pt: chỉ lấy chuỗi đã mã hoá theo glyph; cỡ thật đặt ở lệnh `Tf`
    let nhung = embed_font(font, &chu_tat_ca, 1.0, &mut alloc)?;
    let mut dau_trang: Vec<(u32, u32)> = Vec::new();
    for _ in 0..tong {
        dau_trang.push((alloc.bump(), alloc.bump()));
    }
    let ref_of = |n: u32| Ref::new(n as i32);
    let mut vat: Vec<NewObject> = nhung.objects.clone();
    vat.push(single(1, |c, r| {
        c.indirect(r).dict().pair(Name(b"Type"), Name(b"Catalog")).pair(Name(b"Pages"), Ref::new(2));
    }));
    vat.push(single(2, |c, r| {
        c.pages(r).kids(dau_trang.iter().map(|(p, _)| ref_of(*p))).count(tong as i32);
    }));
    let mut thu_tu = 0usize;
    for (t, (so_trang, so_nd)) in trang.iter().zip(&dau_trang) {
        let mut nd = Content::new();
        for &(y, x1, x2, do_day) in &t.vach {
            nd.set_stroke_rgb(0.75, 0.77, 0.80);
            nd.set_line_width(do_day as f32);
            nd.move_to(x1 as f32, y as f32);
            nd.line_to(x2 as f32, y as f32);
            nd.stroke();
        }
        for c in &t.chu {
            let bytes = nhung.encoded.get(thu_tu).ok_or_else(|| LoiKy::new(ErrorCode::InternalError, "Báo cáo: lệch số dòng chữ."))?;
            thu_tu += 1;
            if bytes.is_empty() {
                continue;
            }
            nd.begin_text();
            nd.set_fill_rgb(c.mau[0], c.mau[1], c.mau[2]);
            nd.set_font(Name(b"F1"), c.co as f32);
            nd.next_line(c.x as f32, c.y as f32);
            nd.show(Str(bytes));
            nd.end_text();
        }
        let noi_dung = nd.finish();
        let font_ref = ref_of(nhung.type0);
        vat.push(single(*so_trang, |c, r| {
            let mut p = c.page(r);
            p.media_box(PdfRect::new(0.0, 0.0, RONG as f32, CAO as f32)).parent(Ref::new(2)).contents(ref_of(*so_nd));
            p.resources().fonts().pair(Name(b"F1"), font_ref);
            p.finish();
        }));
        vat.push(single(*so_nd, |c, r| {
            c.stream(r, &noi_dung);
        }));
    }
    vat.sort_by_key(|o| o.number);
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut vi_tri = Vec::with_capacity(vat.len());
    for (i, o) in vat.iter().enumerate() {
        if o.number as usize != i + 1 {
            return Err(LoiKy::new(ErrorCode::InternalError, "Báo cáo: số object không liên tục."));
        }
        vi_tri.push(out.len());
        out.extend_from_slice(&o.bytes);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", vat.len() + 1).as_bytes());
    for v in vi_tri {
        out.extend_from_slice(format!("{v:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", vat.len() + 1).as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use unicode_normalization::UnicodeNormalization;

    use super::*;
    use crate::chuc_nang::ky_so::core::kiem_tra::{verify_pdf, VerifyOptions};
    use crate::chuc_nang::ky_so::core::pdf::fixture;

    fn mau_hop_le() -> PdfReport {
        let mut r = verify_pdf(&fixture("verify/ky-tsa.pdf"), VerifyOptions::default()).unwrap();
        r.verdict = Verdict::ValidTrusted;
        for s in &mut r.signatures {
            s.verdict = Verdict::ValidTrusted;
            s.reason = None;
        }
        r
    }

    fn dau() -> DauBaoCao {
        DauBaoCao { thoi_diem: "30/11/2026 10:15:00".into(), may: "PC-01".into(), phien_ban: "Sao Mai 2.10.0".into(), pham_vi: "VanBan_DaKySo".into(), kiem_thu_hoi: false }
    }

    fn chu_cua(pdf: &[u8]) -> (usize, String) {
        let tl = mupdf::Document::from_bytes(pdf, "application/pdf").expect("mupdf mở được báo cáo");
        let n = tl.page_count().unwrap() as usize;
        let mut chu = String::new();
        for i in 0..n {
            let t = tl.load_page(i as i32).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap();
            chu.push_str(&t.to_text().unwrap());
            chu.push('\n');
        }
        (n, chu.nfc().collect())
    }

    #[test]
    fn bao_cao_mo_duoc_va_co_chu_tieng_viet_dung() {
        let hong = verify_pdf(&fixture("verify/sua-roi-ky-them.pdf"), VerifyOptions::default()).unwrap();
        let ds = vec![
            KetQuaFile { ten: "HS_01/QD_45.pdf".into(), ket_qua: Ok(mau_hop_le()) },
            KetQuaFile { ten: "HS_02/QD_46.pdf".into(), ket_qua: Ok(hong) },
            KetQuaFile { ten: "hong.pdf".into(), ket_qua: Err("File không phải PDF.".into()) },
        ];
        let pdf = dung_bao_cao(&dau(), &ds).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let (so_trang, chu) = chu_cua(&pdf);
        assert!(so_trang >= 1);
        let nfc = |s: &str| s.nfc().collect::<String>();
        for can in ["BÁO CÁO KIỂM TRA CHỮ KÝ SỐ", "Hợp lệ", "Không hợp lệ", "HS_01/QD_45.pdf", "Văn bản bị sửa sau khi ký", "Không đọc được file: File không phải PDF.", "Tổng 3 file: 1 hợp lệ · 2 không hợp lệ"] {
            assert!(chu.contains(&nfc(can)), "báo cáo thiếu “{can}”:\n{chu}");
        }
        assert!(chu.contains("Trang 1/"), "có số trang");
    }

    #[test]
    fn nhieu_file_ra_nhieu_trang_va_moi_file_co_mat() {
        let mut ds = Vec::new();
        for i in 0..60 {
            ds.push(KetQuaFile { ten: format!("Phong_{:02}/file_{i:03}.pdf", i % 7), ket_qua: Ok(mau_hop_le()) });
        }
        let pdf = dung_bao_cao(&dau(), &ds).unwrap();
        let (so_trang, chu) = chu_cua(&pdf);
        assert!(so_trang > 1, "60 file phải sang nhiều trang, có {so_trang}");
        assert!(chu.contains("file_000.pdf") && chu.contains("file_059.pdf"));
        assert!(chu.contains(&format!("Trang {so_trang}/{so_trang}")));
    }

    #[test]
    fn ten_dai_khong_dau_cach_van_ngat_dong_trong_le() {
        let ten = format!("{}.pdf", "A".repeat(180));
        let ds = vec![KetQuaFile { ten, ket_qua: Err("x".into()) }];
        let pdf = dung_bao_cao(&dau(), &ds).unwrap();
        let (_, chu) = chu_cua(&pdf);
        assert!(chu.matches('A').count() >= 180, "không mất chữ khi cắt dòng");
    }

    #[test]
    fn phan_nhom_ket_luan() {
        assert_eq!(nhom_cua(Verdict::ValidTrusted), NhomKq::HopLe);
        assert_eq!(nhom_cua(Verdict::RevocationUnknown), NhomKq::HopLe, "chưa kiểm được thu hồi không phải lỗi");
        assert_eq!(nhom_cua(Verdict::Unsigned), NhomKq::KhongCoChuKy);
        assert_eq!(nhom_cua(Verdict::NoTimestamp), NhomKq::ChuaXacDinh);
        assert_eq!(nhom_cua(Verdict::UntrustedSigner), NhomKq::KhongHopLe);
        assert_eq!(nhom_cua(Verdict::InvalidSignature), NhomKq::KhongHopLe);
        assert_eq!(nhom_file(&Err("x".into())), NhomKq::KhongHopLe);
    }
}
