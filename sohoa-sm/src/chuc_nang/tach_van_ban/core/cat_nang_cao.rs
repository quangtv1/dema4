//! Cắt nâng cao: ô chip dải trang áp cho cả thư mục. Trong từng văn bản (sau bỏ trang trắng, cắt theo S / I) chỉ lấy
//! hợp các trang theo chip; trang đánh số trong văn bản sau khi bỏ trắng, giữ thứ tự vị trí. Không chip = tách theo
//! nhãn như thường. Chip chỉ sống trong bộ nhớ khi thư mục đang mở, không lưu.
//!
//! Cú pháp 1 chip: `trang` hoặc `trang-trang`; `trang` = số ≥ 1 | `last` | `last-K`. `đầu`/`dau`/`first` = `1`,
//! `cuối`/`cuoi` = `last`; không phân biệt hoa thường, có dấu hay không, gạch nối dài (– —) như gạch ngang.

use super::nhan::{DaiVanBan, VanBan};
use std::collections::HashSet;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// 1 mốc trang trong văn bản: số thứ tự từ 1, hoặc tính từ cuối (`Cuoi(0)` = trang cuối, `Cuoi(2)` = `last-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Moc {
    So(usize),
    Cuoi(usize),
}

impl Moc {
    /// Vị trí 1-based trong văn bản `l` trang (có thể ≤ 0 hoặc > `l` khi vượt).
    fn vi_tri(self, l: usize) -> i64 {
        match self {
            Moc::So(n) => n as i64,
            Moc::Cuoi(k) => l as i64 - k as i64,
        }
    }

    fn chu(self) -> String {
        match self {
            Moc::So(n) => n.to_string(),
            Moc::Cuoi(0) => "last".into(),
            Moc::Cuoi(k) => format!("last-{k}"),
        }
    }

    fn chu_viet(self) -> String {
        match self {
            Moc::So(n) => n.to_string(),
            Moc::Cuoi(0) => "cuối".into(),
            Moc::Cuoi(k) => format!("cuối\u{2212}{k}"),
        }
    }
}

/// 1 chip hợp lệ: dải từ `tu` đến `den` (chip 1 trang có `tu == den`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DaiChip {
    pub tu: Moc,
    pub den: Moc,
}

impl DaiChip {
    /// Dạng chuẩn hoá (khoá chống trùng): `1`, `last`, `last-2`, `3-4`, `5-last`.
    pub fn khoa(&self) -> String {
        if self.tu == self.den {
            self.tu.chu()
        } else {
            format!("{}-{}", self.tu.chu(), self.den.chu())
        }
    }

    /// Nhãn chip: `Trang đầu`, `Trang cuối`, `Trang 6`, `Trang 3–4`, `Trang cuối−2`.
    pub fn nhan(&self) -> String {
        format!("Trang {}", self.nhan_ngan())
    }

    /// Nhãn không có chữ "Trang": `đầu`, `cuối`, `6`, `3–4` (huy hiệu lưới, sơ đồ luồng, thanh trạng thái).
    pub fn nhan_ngan(&self) -> String {
        if self.tu == self.den {
            match self.tu {
                Moc::So(1) => "đầu".into(),
                m => m.chu_viet(),
            }
        } else {
            format!("{}\u{2013}{}", self.tu.chu_viet(), self.den.chu_viet())
        }
    }

    /// Thứ tự hiển thị ở thanh trạng thái: đầu → số tăng dần → cuối.
    fn khoa_sap(&self) -> i64 {
        match self.tu {
            Moc::So(n) => n as i64,
            Moc::Cuoi(k) => 1_000_000 - k as i64,
        }
    }

    /// Chỉ số 0-based (đã kẹp trong 0..l) chip lấy từ văn bản `l` trang; rỗng khi dải nằm ngoài văn bản.
    fn lay(&self, l: usize) -> std::ops::Range<usize> {
        let (u, v) = (self.tu.vi_tri(l).max(1), self.den.vi_tri(l).min(l as i64));
        if u > v { 0..0 } else { (u - 1) as usize..v as usize }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    So(usize),
    Last,
    Gach,
}

/// Bỏ dấu, chữ thường, `đ` → `d`, gạch nối dài → `-`, bỏ khoảng trắng; `dau`/`first` → `1`, `cuoi` → `last`.
fn chuan_hoa(s: &str) -> String {
    let t: String = s
        .nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'đ' => 'd',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            c => c,
        })
        .collect();
    t.replace("first", "1").replace("dau", "1").replace("cuoi", "last")
}

fn tach_tu(k: &str, goc: &str) -> Result<Vec<Tok>, String> {
    let loi_hieu = || format!("Không hiểu “{goc}” — dùng số (6), dải (3-4), đầu, cuối, last-2, 5-last");
    let mut ds = Vec::new();
    let c: Vec<char> = k.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '-' => {
                ds.push(Tok::Gach);
                i += 1;
            }
            '0'..='9' => {
                let j = (i..c.len()).find(|&j| !c[j].is_ascii_digit()).unwrap_or(c.len());
                ds.push(Tok::So(c[i..j].iter().collect::<String>().parse().map_err(|_| loi_hieu())?));
                i = j;
            }
            _ if c[i..].iter().take(4).collect::<String>() == "last" => {
                ds.push(Tok::Last);
                i += 4;
            }
            _ => return Err(loi_hieu()),
        }
    }
    Ok(ds)
}

/// `số` | `last` | `last-K` (tham lam: `last-2` là 1 mốc, không phải dải).
fn doc_moc(t: &[Tok], i: &mut usize) -> Option<Moc> {
    match t.get(*i)? {
        Tok::So(n) => {
            *i += 1;
            Some(Moc::So(*n))
        }
        Tok::Last => {
            *i += 1;
            if let (Some(Tok::Gach), Some(Tok::So(k))) = (t.get(*i), t.get(*i + 1)) {
                *i += 2;
                return Some(Moc::Cuoi(*k));
            }
            Some(Moc::Cuoi(0))
        }
        Tok::Gach => None,
    }
}

/// Đọc 1 chip người gõ. Lỗi: rỗng, không hiểu, trang 0, dải ngược (gợi ý dải đúng).
pub fn doc_chip(raw: &str) -> Result<DaiChip, String> {
    let goc = raw.trim();
    if goc.is_empty() {
        return Err("Mục rỗng".into());
    }
    let k = chuan_hoa(goc);
    let loi_hieu = || format!("Không hiểu “{goc}” — dùng số (6), dải (3-4), đầu, cuối, last-2, 5-last");
    let t = tach_tu(&k, goc)?;
    let mut i = 0;
    let tu = doc_moc(&t, &mut i).ok_or_else(loi_hieu)?;
    let den = if i == t.len() {
        tu
    } else if t.get(i) == Some(&Tok::Gach) {
        i += 1;
        let d = doc_moc(&t, &mut i).ok_or_else(loi_hieu)?;
        if i != t.len() {
            return Err(loi_hieu());
        }
        d
    } else {
        return Err(loi_hieu());
    };
    if tu == Moc::So(0) || den == Moc::So(0) {
        return Err("Trang đánh số từ 1 (không có trang 0)".into());
    }
    let ngc = match (tu, den) {
        (Moc::So(a), Moc::So(b)) => a > b,
        (Moc::Cuoi(a), Moc::Cuoi(b)) => a < b,
        _ => false,
    };
    if ngc {
        let dung = DaiChip { tu: den, den: tu }.khoa();
        return Err(format!("Dải ngược “{}” — ý bạn là {dung}?", DaiChip { tu, den }.khoa()));
    }
    Ok(DaiChip { tu, den })
}

/// Khoá chống trùng của 1 chip người gõ: dạng chuẩn hoá nếu hợp lệ, không thì chữ đã chuẩn hoá.
pub fn khoa_chip(raw: &str) -> String {
    doc_chip(raw).map_or_else(|_| chuan_hoa(raw), |c| c.khoa())
}

/// Tách chuỗi nhiều chip gõ một dòng (`đầu, 3-4; cuối` / `đầu + cuối`): ngăn bởi `,` `;` `+`, bỏ mục rỗng.
pub fn tach_chuoi_chip(s: &str) -> Vec<String> {
    s.split([',', ';', '+']).map(str::trim).filter(|c| !c.is_empty()).map(str::to_string).collect()
}

/// Các trang (đánh số từ 1, tăng dần, không trùng) của văn bản `n` trang theo chuỗi chip `s` (cú pháp như ô chip,
/// ngăn bởi `,` `;` `+`). Chuỗi trống → mọi trang; chip lỗi bỏ qua.
pub fn trang_theo_chuoi(s: &str, n: usize) -> Vec<usize> {
    let chip = tach_chuoi_chip(s);
    if chip.is_empty() {
        return (1..=n).collect();
    }
    let cat = CatNangCao::moi(chip);
    cat.chip_lay(n).iter().enumerate().filter(|(_, k)| k.is_some()).map(|(i, _)| i + 1).collect()
}

/// Thêm 1 chip vào danh sách. Chip rỗng → bỏ qua (`Ok(false)`); trùng chip cũ → `Err(chỉ số chip cũ)` (để nháy);
/// thêm được → `Ok(true)`.
pub fn them_chip(ds: &mut Vec<String>, raw: &str) -> Result<bool, usize> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(false);
    }
    let khoa = khoa_chip(raw);
    if let Some(i) = ds.iter().position(|c| khoa_chip(c) == khoa) {
        return Err(i);
    }
    ds.push(raw.to_string());
    Ok(true)
}

/// Bộ chip đang áp cho cả thư mục: chuỗi người gõ + kết quả đọc từng chip.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatNangCao {
    chip: Vec<String>,
    doc: Vec<Result<DaiChip, String>>,
    hop_le: Vec<DaiChip>,
}

impl CatNangCao {
    pub fn moi(chip: Vec<String>) -> Self {
        let doc: Vec<_> = chip.iter().map(|c| doc_chip(c)).collect();
        let hop_le = doc.iter().filter_map(|d| d.as_ref().ok().copied()).collect();
        Self { chip, doc, hop_le }
    }

    /// Chuỗi gốc người gõ, theo thứ tự.
    pub fn chip(&self) -> &[String] {
        &self.chip
    }

    /// Kết quả đọc từng chip (cùng thứ tự `chip()`): chip hợp lệ hoặc lý do lỗi.
    pub fn doc(&self) -> &[Result<DaiChip, String>] {
        &self.doc
    }

    /// Có chip nào (kể cả lỗi) — cắt nâng cao đang bật.
    pub fn co_chip(&self) -> bool {
        !self.chip.is_empty()
    }

    /// Lý do lỗi của chip lỗi đầu tiên (khoá nút Tách).
    pub fn loi(&self) -> Option<&str> {
        self.doc.iter().find_map(|d| d.as_ref().err().map(String::as_str))
    }

    pub fn so_loi(&self) -> usize {
        self.doc.iter().filter(|d| d.is_err()).count()
    }

    /// Chip hợp lệ xếp đầu → số → cuối, nối ` + `: `đầu + 3–4 + cuối` (+ ` (N lỗi)`); không chip = `theo nhãn`.
    pub fn tom_tat(&self) -> String {
        if !self.co_chip() {
            return "theo nhãn".into();
        }
        let mut ok = self.hop_le.clone();
        ok.sort_by_key(DaiChip::khoa_sap);
        let mut s = ok.iter().map(DaiChip::nhan_ngan).collect::<Vec<_>>().join(" + ");
        if self.so_loi() > 0 {
            s.push_str(&format!(" ({} lỗi)", self.so_loi()));
        }
        s
    }

    /// Chip đầu tiên (theo thứ tự gõ, bỏ chip lỗi) lấy từng vị trí 1..=l của 1 văn bản `l` trang.
    fn chip_lay(&self, l: usize) -> Vec<Option<usize>> {
        let mut lay = vec![None; l];
        for (k, c) in self.hop_le.iter().enumerate() {
            for q in c.lay(l) {
                lay[q].get_or_insert(k);
            }
        }
        lay
    }

    /// Số trang chip lấy được của 1 văn bản `l` trang (không chip → `None`).
    pub fn so_trang_lay(&self, l: usize) -> Option<usize> {
        self.co_chip().then(|| self.chip_lay(l).iter().filter(|k| k.is_some()).count())
    }

    /// Áp lên các văn bản của 1 hồ sơ. Không chip → trả nguyên; có chip mà chưa chip nào hợp lệ → không văn bản nào.
    pub fn ap(&self, dai: DaiVanBan) -> DaiVanBan {
        if !self.co_chip() {
            return dai;
        }
        ap_cat(dai, &self.hop_le)
    }

    /// Mỗi trang gốc được lấy: (trang gốc, số file trong hồ sơ, nhãn ngắn chip lấy trang đó). `dai` = văn bản trước khi
    /// áp chip (tính ở tab Hồ sơ để vẽ huy hiệu trên lưới).
    pub fn huy_hieu(&self, dai: &DaiVanBan) -> Vec<(usize, usize, String)> {
        let mut kq = Vec::new();
        let mut so = 0;
        for vb in &dai.van_ban {
            let lay = self.chip_lay(vb.trang_giu.len());
            if lay.iter().all(Option::is_none) {
                continue;
            }
            so += 1;
            for (&(p, _), k) in vb.trang_giu.iter().zip(&lay) {
                if let Some(k) = k {
                    kq.push((p, so, self.hop_le[*k].nhan_ngan()));
                }
            }
        }
        kq
    }
}

/// Áp chip hợp lệ lên các văn bản: mỗi văn bản chỉ giữ hợp các trang chip lấy (đánh số sau bỏ trắng, giữ thứ tự vị trí);
/// trang không lấy vào `bo`; văn bản không còn trang bị bỏ (kèm cảnh báo); đánh lại số part. Luôn ghi lại file (không
/// chép nguyên).
pub fn ap_cat(dai: DaiVanBan, chip: &[DaiChip]) -> DaiVanBan {
    let cat = CatNangCao { chip: Vec::new(), doc: Vec::new(), hop_le: chip.to_vec() };
    let mut kq = DaiVanBan { van_ban: Vec::new(), nguyen_ven: false, canh_bao: dai.canh_bao };
    for vb in dai.van_ban {
        let lay = cat.chip_lay(vb.trang_giu.len());
        let trang_giu: Vec<(usize, u16)> = vb.trang_giu.iter().zip(&lay).filter(|(_, k)| k.is_some()).map(|(t, _)| *t).collect();
        if trang_giu.is_empty() {
            kq.canh_bao.push(format!("văn bản tr.{}–{} không có trang theo chip, không tách", vb.tu, vb.den));
            continue;
        }
        let khong_lay: HashSet<usize> = vb.trang_giu.iter().zip(&lay).filter(|(_, k)| k.is_none()).map(|((p, _), _)| *p).collect();
        let bo: Vec<usize> = vb.trang_dai.iter().copied().filter(|p| vb.bo.contains(p) || khong_lay.contains(p)).collect();
        let trang_dai = trang_giu.iter().map(|t| t.0).collect();
        kq.van_ban.push(VanBan { so: kq.van_ban.len() + 1, tu: vb.tu, den: vb.den, trang_dai, bo, trang_giu });
    }
    kq
}

/// Gọn danh sách trang gốc tăng dần: `[2,3,4,5,7]` → `2–5, 7`; trang `n` (cuối hồ sơ) ghi `cuối`.
pub fn gon_trang(ps: &[usize], n: usize) -> String {
    let t = |x: usize| if x == n { "cuối".to_string() } else { x.to_string() };
    let mut ra = Vec::new();
    let mut k = 0;
    while k < ps.len() {
        let mut m = k;
        while m + 1 < ps.len() && ps[m + 1] == ps[m] + 1 {
            m += 1;
        }
        ra.push(if m > k { format!("{}\u{2013}{}", t(ps[k]), t(ps[m])) } else { t(ps[k]) });
        k = m + 1;
    }
    ra.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trang_theo_chuoi_chip() {
        assert_eq!(trang_theo_chuoi("", 3), [1, 2, 3], "trống = mọi trang");
        assert_eq!(trang_theo_chuoi("đầu, cuối", 5), [1, 5]);
        assert_eq!(trang_theo_chuoi("đầu + cuối", 1), [1]);
        assert_eq!(trang_theo_chuoi("cuối", 4), [4]);
        assert_eq!(trang_theo_chuoi("2-cuối; 1", 4), [1, 2, 3, 4]);
        assert_eq!(trang_theo_chuoi("3-9", 4), [3, 4], "dải vượt số trang bị kẹp");
        assert!(trang_theo_chuoi("7", 4).is_empty());
    }
    use crate::chuc_nang::tach_van_ban::core::nhan::{tinh_dai_theo_thu_tu, Nhan};
    use std::collections::BTreeMap;

    #[test]
    fn so_trang_lay_dem_trang_chip_lay_va_none_khi_khong_chip() {
        assert_eq!(CatNangCao::default().so_trang_lay(6), None);
        let c = CatNangCao::moi(vec!["2-3".into()]);
        assert_eq!(c.so_trang_lay(6), Some(2));
        assert_eq!(CatNangCao::moi(vec!["đầu".into(), "cuối".into()]).so_trang_lay(6), Some(2));
    }

    fn khoa(s: &str) -> String {
        doc_chip(s).unwrap_or_else(|e| panic!("{s}: {e}")).khoa()
    }

    #[test]
    fn doc_chip_hop_le_cac_dang() {
        for (vao, khoa_ra, nhan) in [
            ("1", "1", "Trang đầu"),
            ("đầu", "1", "Trang đầu"),
            ("dau", "1", "Trang đầu"),
            ("FIRST", "1", "Trang đầu"),
            ("ĐẦU", "1", "Trang đầu"),
            ("last", "last", "Trang cuối"),
            ("cuối", "last", "Trang cuối"),
            ("Cuoi", "last", "Trang cuối"),
            ("6", "6", "Trang 6"),
            ("3-4", "3-4", "Trang 3–4"),
            (" 3 – 4 ", "3-4", "Trang 3–4"),
            ("3—4", "3-4", "Trang 3–4"),
            ("5-last", "5-last", "Trang 5–cuối"),
            ("5-cuối", "5-last", "Trang 5–cuối"),
            ("last-2", "last-2", "Trang cuối\u{2212}2"),
            ("LAST-2", "last-2", "Trang cuối\u{2212}2"),
            ("last-3-last-1", "last-3-last-1", "Trang cuối\u{2212}3–cuối\u{2212}1"),
            ("3-3", "3", "Trang 3"),
            ("đầu-3", "1-3", "Trang 1–3"),
        ] {
            let c = doc_chip(vao).unwrap_or_else(|e| panic!("{vao}: {e}"));
            assert_eq!(c.khoa(), khoa_ra, "{vao}");
            assert_eq!(c.nhan(), nhan, "{vao}");
        }
    }

    #[test]
    fn doc_chip_dang_nfd_va_gach_dai() {
        // "đầu" / "cuối" dạng NFD (gõ trên macOS) cho cùng kết quả
        assert_eq!(khoa("\u{0111}a\u{0302}\u{0300}u"), "1");
        assert_eq!(khoa("cuo\u{0302}\u{0301}i"), "last");
        assert_eq!(khoa("5\u{2212}7"), "5-7");
    }

    #[test]
    fn doc_chip_loi() {
        for (vao, co) in [
            ("", "rỗng"),
            ("   ", "rỗng"),
            ("abc", "Không hiểu"),
            ("0", "trang 0"),
            ("0-3", "trang 0"),
            ("3-0", "trang 0"),
            ("5-3", "ý bạn là 3-5"),
            ("last-1-last-3", "ý bạn là last-3-last-1"),
            ("3-4-5", "Không hiểu"),
            ("-3", "Không hiểu"),
            ("3-", "Không hiểu"),
            ("last2", "Không hiểu"),
            ("99999999999999999999999", "Không hiểu"),
        ] {
            let e = doc_chip(vao).expect_err(vao);
            assert!(e.contains(co), "{vao}: {e}");
        }
    }

    #[test]
    fn them_chip_chong_trung_theo_dang_chuan_hoa() {
        let mut ds = Vec::new();
        assert_eq!(them_chip(&mut ds, "đầu"), Ok(true));
        assert_eq!(them_chip(&mut ds, "3-4"), Ok(true));
        assert_eq!(them_chip(&mut ds, "1"), Err(0), "1 trùng đầu");
        assert_eq!(them_chip(&mut ds, "FIRST"), Err(0));
        assert_eq!(them_chip(&mut ds, "3 – 4"), Err(1));
        assert_eq!(them_chip(&mut ds, "  "), Ok(false));
        // chip lỗi cũng chống trùng theo chữ chuẩn hoá
        assert_eq!(them_chip(&mut ds, "ABC"), Ok(true));
        assert_eq!(them_chip(&mut ds, "abc"), Err(2));
        assert_eq!(ds, ["đầu", "3-4", "ABC"]);
    }

    #[test]
    fn tom_tat_va_cat_nang_cao_loi() {
        let c = CatNangCao::moi(vec!["cuối".into(), "3-4".into(), "đầu".into(), "5-3".into()]);
        assert_eq!(c.tom_tat(), "đầu + 3–4 + cuối (1 lỗi)");
        assert!(c.loi().unwrap().contains("Dải ngược"));
        assert_eq!(CatNangCao::default().tom_tat(), "theo nhãn");
        assert!(CatNangCao::default().loi().is_none());
    }

    /// Hồ sơ `n` trang, nhãn cho trước, thứ tự gốc.
    fn dai_goc(n: usize, nhan: &[(usize, Nhan)]) -> DaiVanBan {
        let nh: BTreeMap<usize, Nhan> = nhan.iter().copied().collect();
        tinh_dai_theo_thu_tu(&(1..=n).collect::<Vec<_>>(), &nh, &BTreeMap::new())
    }

    fn cat(ds: &[&str]) -> CatNangCao {
        CatNangCao::moi(ds.iter().map(|s| s.to_string()).collect())
    }

    fn trang(d: &DaiVanBan) -> Vec<Vec<usize>> {
        d.van_ban.iter().map(|v| v.trang_giu.iter().map(|t| t.0).collect()).collect()
    }

    #[test]
    fn ap_cat_nhieu_trang_hop_cac_chip_giu_thu_tu() {
        let dai = dai_goc(10, &[]);
        // Hồ sơ không nhãn vẫn bị cắt: văn bản duy nhất 1..=10
        let kq = cat(&["cuối", "3-4", "đầu"]).ap(dai);
        assert_eq!(trang(&kq), [vec![1, 3, 4, 10]]);
        assert!(!kq.nguyen_ven);
        assert_eq!(kq.van_ban[0].bo, [2, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn ap_cat_van_ban_1_trang_va_vuot_so_trang() {
        // Index ở 3 và 5: văn bản 1 = tr.1–2, văn bản 2 = tr.4, văn bản 3 = tr.6–7
        let dai = dai_goc(7, &[(3, Nhan::Index), (5, Nhan::Index)]);
        assert_eq!(trang(&dai), [vec![1, 2], vec![4], vec![6, 7]]);
        let kq = cat(&["last-2"]).ap(dai.clone());
        // last-2 vượt: văn bản 2 trang → vị trí 0 (không có); 1 trang → -1; chỉ văn bản không đủ thì rỗng
        assert!(kq.van_ban.is_empty());
        assert_eq!(kq.canh_bao.len(), 3);
        let kq = cat(&["2-5"]).ap(dai.clone());
        assert_eq!(trang(&kq), [vec![2], vec![7]]);
        let kq = cat(&["cuối"]).ap(dai.clone());
        assert_eq!(trang(&kq), [vec![2], vec![4], vec![7]]);
        assert_eq!(kq.van_ban.iter().map(|v| v.so).collect::<Vec<_>>(), [1, 2, 3]);
        let kq = cat(&["đầu"]).ap(dai);
        assert_eq!(trang(&kq), [vec![1], vec![4], vec![6]], "văn bản 1 trang: đầu = cuối = chính nó");
    }

    #[test]
    fn ap_cat_last_tru_k_va_dai_vuot() {
        let dai = dai_goc(6, &[]);
        assert_eq!(trang(&cat(&["last-2"]).ap(dai.clone())), [vec![4]]);
        assert_eq!(trang(&cat(&["last-1-last"]).ap(dai.clone())), [vec![5, 6]]);
        assert_eq!(trang(&cat(&["5-99"]).ap(dai.clone())), [vec![5, 6]], "dải vượt số trang lấy phần có");
        assert!(cat(&["8-9"]).ap(dai.clone()).van_ban.is_empty());
        assert_eq!(trang(&cat(&["last-9-2"]).ap(dai)), [vec![1, 2]], "mốc âm kẹp về trang 1");
    }

    #[test]
    fn ap_cat_bo_trang_xen_giua_va_dem_sau_bo_trang() {
        // 9 trang: tr.1 Index, tr.4 trắng, tr.6 Split, tr.8 trắng. Văn bản 1 = 2,3,(4 bỏ),5; văn bản 2 = 6,7,(8 bỏ),9
        let dai = dai_goc(9, &[(1, Nhan::Index), (4, Nhan::Trang), (6, Nhan::Split), (8, Nhan::Trang)]);
        assert_eq!(trang(&dai), [vec![2, 3, 5], vec![6, 7, 9]]);
        // "đầu" = trang đầu sau bỏ trắng; "3" = trang thứ 3 trong văn bản (đánh số sau bỏ trắng)
        let kq = cat(&["đầu", "3"]).ap(dai.clone());
        assert_eq!(trang(&kq), [vec![2, 5], vec![6, 9]]);
        assert_eq!(kq.van_ban[0].bo, [3, 4], "trang không lấy + trang trắng đã bỏ, theo vị trí");
        assert_eq!(kq.van_ban[1].bo, [7, 8]);
        assert_eq!((kq.van_ban[1].so, kq.van_ban[1].tu, kq.van_ban[1].den), (2, 6, 9));
        assert_eq!(kq.van_ban[1].trang_dai, [6, 9]);
        // Chỉ chip cuối: văn bản 2 trang cuối = 9
        assert_eq!(trang(&cat(&["cuối"]).ap(dai)), [vec![5], vec![9]]);
    }

    #[test]
    fn ap_cat_van_ban_rong_khong_sinh_file_va_danh_so_lai() {
        // Văn bản 1 có 1 trang, văn bản 2 có 3 trang; chip 2-3 chỉ lấy ở văn bản 2
        let dai = dai_goc(6, &[(2, Nhan::Index)]);
        assert_eq!(trang(&dai), [vec![1], vec![3, 4, 5, 6]]);
        let kq = cat(&["2-3"]).ap(dai);
        assert_eq!(trang(&kq), [vec![4, 5]]);
        assert_eq!(kq.van_ban[0].so, 1, "đánh lại số part liên tục");
        assert_eq!(kq.canh_bao.len(), 1);
        assert!(kq.canh_bao[0].contains("không có trang theo chip"));
    }

    #[test]
    fn ap_cat_theo_thu_tu_vi_tri_sau_keo_tha() {
        // Thứ tự 3,1,2,5,4; Split ở trang gốc 5 → văn bản 1 = vị trí 1–3 (3,1,2); văn bản 2 = 5,4
        let nh: BTreeMap<usize, Nhan> = [(5, Nhan::Split)].into_iter().collect();
        let dai = tinh_dai_theo_thu_tu(&[3, 1, 2, 5, 4], &nh, &BTreeMap::new());
        assert_eq!(trang(&dai), [vec![3, 1, 2], vec![5, 4]]);
        let kq = cat(&["đầu", "cuối"]).ap(dai);
        assert_eq!(trang(&kq), [vec![3, 2], vec![5, 4]], "theo vị trí, không theo số trang gốc");
    }

    #[test]
    fn chip_rong_giu_nguyen_chi_loi_khong_file() {
        let dai = dai_goc(5, &[(3, Nhan::Split)]);
        assert_eq!(CatNangCao::default().ap(dai.clone()), dai, "ô rỗng = y nguyên");
        let nguyen = dai_goc(4, &[]);
        assert!(CatNangCao::default().ap(nguyen.clone()).nguyen_ven && nguyen.nguyen_ven);
        let kq = cat(&["5-3", "abc"]).ap(dai);
        assert!(kq.van_ban.is_empty(), "chỉ có chip lỗi → không văn bản nào");
    }

    #[test]
    fn huy_hieu_theo_chip_dau_tien_lay_trang() {
        let dai = dai_goc(7, &[(3, Nhan::Index), (5, Nhan::Index)]); // [1,2] [4] [6,7]
        let c = cat(&["2-3", "cuối", "đầu"]);
        let hh = c.huy_hieu(&dai);
        // Chip 0 = "2-3" (lấy vị trí 2 của văn bản 1 → tr.2, và tr.7); chip 1 = cuối; chip 2 = đầu
        assert_eq!(hh, [(1, 1, "đầu".to_string()), (2, 1, "2–3".to_string()), (4, 2, "cuối".to_string()), (6, 3, "đầu".to_string()), (7, 3, "2–3".to_string())]);
        assert!(CatNangCao::default().huy_hieu(&dai).is_empty());
    }

    #[test]
    fn gon_trang_dai_va_cuoi() {
        assert_eq!(gon_trang(&[2, 3, 4, 5, 7], 20), "2–5, 7");
        assert_eq!(gon_trang(&[1, 3, 4, 20], 20), "1, 3–4, cuối");
        assert_eq!(gon_trang(&[18, 19, 20], 20), "18–cuối");
        assert_eq!(gon_trang(&[], 5), "");
    }
}
