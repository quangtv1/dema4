//! Đầu ra khi tách: nơi ghi (6 kiểu Ghi ra), mẫu tên (`{hoso}`, `{thumuc}`, `{n}`, `{nK}`), số bắt đầu, hồ sơ 1 văn
//! bản giữ tên gốc. Cùng một hàm dựng đường dẫn cho xem trước (popup Kết quả tách) và lệnh tách, nên điều người dùng
//! thấy trước đúng là điều sẽ ghi.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::tach::{kiem_mau_ten, ten_van_ban};

/// Nơi ghi văn bản tách ra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum GhiRa {
    /// `<đích>/<phông>/<hộp>/<hồ sơ>/<văn bản>` (như các bản trước).
    #[default]
    TheoHoSo,
    /// `<đích>/<phông>/<hộp>/<văn bản>`: văn bản các hồ sơ chung thư mục hộp.
    TheoHop,
    /// `<đích>/<văn bản>`: tất cả một thư mục.
    DonChung,
    /// Ngay cạnh file gốc.
    CanhGoc,
    /// Cạnh file gốc, mỗi hồ sơ một thư mục con.
    CanhGocThuMuc,
    /// Cạnh file gốc; hồ sơ 1 văn bản ghi đè file gốc (giữ tên gốc).
    GhiDe,
}

impl GhiRa {
    /// Nhóm "Vào thư mục đích" rồi nhóm "Cạnh file gốc".
    pub const TAT_CA: [GhiRa; 6] = [GhiRa::TheoHoSo, GhiRa::TheoHop, GhiRa::DonChung, GhiRa::CanhGoc, GhiRa::CanhGocThuMuc, GhiRa::GhiDe];

    pub fn ten(self) -> &'static str {
        match self {
            GhiRa::TheoHoSo => "Theo hồ sơ",
            GhiRa::TheoHop => "Theo hộp",
            GhiRa::DonChung => "Dồn chung",
            GhiRa::CanhGoc => "Cạnh gốc",
            GhiRa::CanhGocThuMuc => "Cạnh gốc + thư mục",
            GhiRa::GhiDe => "Ghi đè",
        }
    }

    pub fn mo_ta(self) -> &'static str {
        match self {
            GhiRa::TheoHoSo => "Giữ phông / hộp, mỗi hồ sơ một thư mục",
            GhiRa::TheoHop => "Giữ phông / hộp, file của các hồ sơ chung thư mục hộp",
            GhiRa::DonChung => "Tất cả file vào một thư mục",
            GhiRa::CanhGoc => "File tách nằm ngay cạnh file gốc",
            GhiRa::CanhGocThuMuc => "Cạnh file gốc, mỗi hồ sơ một thư mục con",
            GhiRa::GhiDe => "Hồ sơ 1 văn bản ghi đè file gốc, còn lại để cạnh gốc",
        }
    }

    /// Khoá trong file cấu hình.
    pub fn khoa(self) -> &'static str {
        match self {
            GhiRa::TheoHoSo => "ho_so",
            GhiRa::TheoHop => "hop",
            GhiRa::DonChung => "don",
            GhiRa::CanhGoc => "canh",
            GhiRa::CanhGocThuMuc => "canh_thu_muc",
            GhiRa::GhiDe => "ghi_de",
        }
    }

    pub fn tu_khoa(k: &str) -> Option<GhiRa> {
        GhiRa::TAT_CA.into_iter().find(|g| g.khoa() == k)
    }

    /// Ghi cạnh file gốc (không dùng thư mục đích).
    pub fn canh_goc(self) -> bool {
        matches!(self, GhiRa::CanhGoc | GhiRa::CanhGocThuMuc | GhiRa::GhiDe)
    }

    /// Mỗi hồ sơ có thư mục riêng (dọn được văn bản cũ của lần tách trước mà không đụng file khác).
    pub fn thu_muc_rieng(self) -> bool {
        matches!(self, GhiRa::TheoHoSo | GhiRa::CanhGocThuMuc)
    }
}

/// Cấu hình đầu ra áp cho cả lô (ngoài mẫu tên và thư mục đích).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DauRa {
    pub ghi_ra: GhiRa,
    /// Số của văn bản đầu tiên mỗi hồ sơ (`{n}` = số bắt đầu + thứ tự − 1).
    pub so_bat_dau: usize,
    /// Hồ sơ chỉ 1 văn bản: giữ nguyên tên file gốc thay cho mẫu tên.
    pub giu_ten: bool,
}

impl Default for DauRa {
    fn default() -> Self {
        DauRa { ghi_ra: GhiRa::TheoHoSo, so_bat_dau: 1, giu_ten: false }
    }
}

/// Thư mục đích (kiểu ghi vào thư mục đích). `dich` = đường dẫn người dùng gõ (trống = `<cha>/<tên nguồn>_vanban`, `cha`
/// trống = cạnh thư mục nguồn). Kiểu cạnh gốc trả thẳng thư mục nguồn. Đích không được nằm trong nguồn.
pub fn thu_muc_dich(nguon: &Path, cha: &str, dich: &str, ghi_ra: GhiRa) -> Result<PathBuf, String> {
    if ghi_ra.canh_goc() {
        return Ok(nguon.to_path_buf());
    }
    let dich = dich.trim();
    if dich.is_empty() {
        let cha = cha.trim();
        return super::tach::thu_muc_ra(nguon, (!cha.is_empty()).then(|| Path::new(cha)));
    }
    let ra = PathBuf::from(dich);
    if crate::chung::duong_dan::nam_trong(&ra, nguon) {
        return Err(format!("thư mục lưu kết quả {} nằm trong thư mục nguồn — lần quét sau sẽ lẫn kết quả", ra.display()));
    }
    Ok(ra)
}

/// Thư mục chứa hồ sơ `pdf` (tương đối so với `nguon`; hồ sơ nằm thẳng trong nguồn → rỗng).
fn thu_muc_con<'a>(nguon: &Path, pdf: &'a Path) -> &'a Path {
    pdf.parent().and_then(|p| p.strip_prefix(nguon).ok()).unwrap_or(Path::new(""))
}

fn ten_ho_so(pdf: &Path) -> String {
    pdf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Giá trị `{thumuc}`: tên thư mục chứa file hồ sơ (thường là hộp).
pub fn ten_thu_muc(pdf: &Path) -> String {
    pdf.parent().and_then(Path::file_name).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Thư mục ghi văn bản của hồ sơ `pdf`.
pub fn thu_muc_van_ban(nguon: &Path, ra: &Path, pdf: &Path, ghi_ra: GhiRa) -> PathBuf {
    let cha = pdf.parent().unwrap_or(nguon);
    match ghi_ra {
        GhiRa::TheoHoSo => ra.join(thu_muc_con(nguon, pdf)).join(ten_ho_so(pdf)),
        GhiRa::TheoHop => ra.join(thu_muc_con(nguon, pdf)),
        GhiRa::DonChung => ra.to_path_buf(),
        GhiRa::CanhGoc | GhiRa::GhiDe => cha.to_path_buf(),
        GhiRa::CanhGocThuMuc => cha.join(ten_ho_so(pdf)),
    }
}

/// Mẫu tên đã thay `{thumuc}` của hồ sơ (còn `{hoso}`, `{n}` để `ten_van_ban` thay).
pub fn mau_cua(mau: &str, pdf: &Path) -> String {
    mau.replace("{thumuc}", &ten_thu_muc(pdf))
}

/// Tên file (kèm đuôi) của văn bản thứ `so` (1-based) trong `tong` văn bản của hồ sơ `pdf`.
pub fn ten_file(mau: &str, pdf: &Path, so: usize, tong: usize, dr: &DauRa) -> String {
    if dr.giu_ten && tong == 1 {
        if let Some(t) = pdf.file_name() {
            return t.to_string_lossy().into_owned();
        }
    }
    ten_van_ban(&mau_cua(mau, pdf), &ten_ho_so(pdf), so.saturating_sub(1) + dr.so_bat_dau)
}

/// 1 hồ sơ cần xem trước: file, số văn bản sẽ tạo, có chép nguyên file không (không nhãn, không xoay, không sửa).
#[derive(Debug, Clone)]
pub struct HoSoXem {
    pub pdf: PathBuf,
    pub so_van_ban: usize,
    pub nguyen_ven: bool,
}

/// Điều sẽ xảy ra với 1 file đích.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrangThai {
    TaoMoi,
    /// Hai văn bản cùng một đường dẫn: chặn Tách.
    TrungTen,
    /// Đích là chính file gốc và hồ sơ chép nguyên: không ghi gì.
    GiuNguyen,
    /// Đích là chính file gốc, kiểu Ghi đè: thay file gốc.
    GhiDeGoc,
    /// Đích là chính file gốc nhưng chưa chọn Ghi đè: hỏi trước khi tách.
    SeHoi,
}

impl TrangThai {
    pub const TAT_CA: [TrangThai; 5] = [TrangThai::TaoMoi, TrangThai::TrungTen, TrangThai::GiuNguyen, TrangThai::GhiDeGoc, TrangThai::SeHoi];

    pub fn chu(self) -> &'static str {
        match self {
            TrangThai::TaoMoi => "Tạo mới",
            TrangThai::TrungTen => "Trùng tên",
            TrangThai::GiuNguyen => "Giữ nguyên",
            TrangThai::GhiDeGoc => "Ghi đè gốc",
            TrangThai::SeHoi => "Sẽ hỏi",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileRa {
    pub ho_so: usize,
    pub duong_dan: PathBuf,
    pub trang_thai: TrangThai,
}

/// Kết quả xem trước cả lô.
#[derive(Debug, Clone, Default)]
pub struct KeHoach {
    /// Hồ sơ đầu vào (cùng chỉ số với `FileRa::ho_so`).
    pub ho_so: Vec<HoSoXem>,
    /// Theo thứ tự hồ sơ rồi số văn bản.
    pub file: Vec<FileRa>,
    /// Thư mục chưa có trên đĩa sẽ được tạo.
    pub thu_muc_moi: HashSet<PathBuf>,
    /// Số đường dẫn đích khác nhau.
    pub so_file: usize,
    /// Hồ sơ có file trùng tên.
    pub ho_so_loi: BTreeSet<usize>,
    pub so_trung: usize,
    /// Tên hồ sơ trùng ở 2 thư mục khác nhau (để nói rõ vì sao trùng).
    pub ten_trung: Option<String>,
    /// Mẫu tên thiếu `{n}`.
    pub thieu_n: bool,
    /// Lỗi thư mục đích (nằm trong nguồn…).
    pub loi_dich: Option<String>,
    /// Số file đích trùng file gốc chưa chọn Ghi đè (hỏi trước khi tách).
    pub so_se_hoi: usize,
}

impl KeHoach {
    /// Còn lỗi phải sửa trước khi tách.
    #[cfg(test)]
    pub fn co_loi(&self) -> bool {
        self.thieu_n || self.so_trung > 0 || self.loi_dich.is_some()
    }
}

/// Khoá so đường dẫn: NFC + chữ thường (Windows / macOS không phân biệt hoa thường).
pub fn khoa(p: &Path) -> String {
    crate::chung::duong_dan::nfc(&p.to_string_lossy()).to_lowercase()
}

/// Dựng toàn bộ đường dẫn đích của lô, đếm thư mục mới, phát hiện trùng tên. `ra` = thư mục đích (kết quả
/// `thu_muc_dich`, lỗi truyền qua `loi_dich`).
pub fn lap_ke_hoach(nguon: &Path, ra: Result<&Path, &str>, ho_so: &[HoSoXem], mau: &str, dr: &DauRa) -> KeHoach {
    let mut kh = KeHoach { ho_so: ho_so.to_vec(), thieu_n: kiem_mau_ten(mau).is_err(), loi_dich: ra.err().map(str::to_string), ..Default::default() };
    let ra = ra.unwrap_or(nguon);
    let mut tam: Vec<(usize, PathBuf)> = Vec::new();
    for (i, h) in ho_so.iter().enumerate() {
        let tm = thu_muc_van_ban(nguon, ra, &h.pdf, dr.ghi_ra);
        for so in 1..=h.so_van_ban {
            tam.push((i, tm.join(ten_file(mau, &h.pdf, so, h.so_van_ban, dr))));
        }
    }
    let mut dem: HashMap<String, usize> = HashMap::new();
    for (_, p) in &tam {
        *dem.entry(khoa(p)).or_default() += 1;
    }
    kh.so_file = dem.len();
    // Thư mục mới: đi ngược lên tới thư mục đã có (ghi nhớ để mỗi thư mục chỉ hỏi đĩa 1 lần)
    let mut co_san: HashMap<PathBuf, bool> = HashMap::new();
    for (_, p) in &tam {
        let mut d = p.parent();
        while let Some(x) = d {
            if x.as_os_str().is_empty() {
                break;
            }
            let co = *co_san.entry(x.to_path_buf()).or_insert_with(|| x.is_dir());
            if co {
                break;
            }
            kh.thu_muc_moi.insert(x.to_path_buf());
            d = x.parent();
        }
    }
    for (i, p) in tam {
        let h = &ho_so[i];
        let trang_thai = if dem[&khoa(&p)] > 1 {
            kh.so_trung += 1;
            kh.ho_so_loi.insert(i);
            TrangThai::TrungTen
        } else if khoa(&p) == khoa(&h.pdf) {
            if h.nguyen_ven {
                TrangThai::GiuNguyen
            } else if dr.ghi_ra == GhiRa::GhiDe {
                TrangThai::GhiDeGoc
            } else {
                kh.so_se_hoi += 1;
                TrangThai::SeHoi
            }
        } else {
            TrangThai::TaoMoi
        };
        kh.file.push(FileRa { ho_so: i, duong_dan: p, trang_thai });
    }
    if kh.so_trung > 0 {
        // Hồ sơ cùng tên ở ≥ 2 thư mục và nằm trong số hồ sơ lỗi
        let mut thu_muc_cua: HashMap<String, HashSet<String>> = HashMap::new();
        for &i in &kh.ho_so_loi {
            let p = &ho_so[i].pdf;
            thu_muc_cua.entry(ten_ho_so(p)).or_default().insert(khoa(p.parent().unwrap_or(Path::new(""))));
        }
        let mut ten: Vec<&String> = thu_muc_cua.iter().filter(|(_, d)| d.len() > 1).map(|(t, _)| t).collect();
        ten.sort();
        kh.ten_trung = ten.first().map(|t| t.to_string());
    }
    kh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hs(p: &str, n: usize) -> HoSoXem {
        HoSoXem { pdf: PathBuf::from(p), so_van_ban: n, nguyen_ven: false }
    }

    #[test]
    fn duong_dan_theo_tung_kieu_ghi_ra() {
        let (nguon, ra) = (Path::new("/g/mau2"), Path::new("/g/mau2_vanban"));
        let pdf = Path::new("/g/mau2/P1/HOP 462/4766.pdf");
        let dr = |g| DauRa { ghi_ra: g, ..Default::default() };
        let ds = |g| thu_muc_van_ban(nguon, ra, pdf, g).join(ten_file("{hoso}.{n}", pdf, 2, 3, &dr(g)));
        assert_eq!(ds(GhiRa::TheoHoSo), Path::new("/g/mau2_vanban/P1/HOP 462/4766/4766.2.pdf"));
        assert_eq!(ds(GhiRa::TheoHop), Path::new("/g/mau2_vanban/P1/HOP 462/4766.2.pdf"));
        assert_eq!(ds(GhiRa::DonChung), Path::new("/g/mau2_vanban/4766.2.pdf"));
        assert_eq!(ds(GhiRa::CanhGoc), Path::new("/g/mau2/P1/HOP 462/4766.2.pdf"));
        assert_eq!(ds(GhiRa::CanhGocThuMuc), Path::new("/g/mau2/P1/HOP 462/4766/4766.2.pdf"));
    }

    #[test]
    fn ten_file_so_bat_dau_thu_muc_va_giu_ten() {
        let pdf = Path::new("/g/mau2/HOP 462/4766.PDF");
        let dr = DauRa { so_bat_dau: 5, ..Default::default() };
        assert_eq!(ten_file("{thumuc}_{hoso}_{n3}", pdf, 2, 3, &dr), "HOP 462_4766_006.pdf");
        let giu = DauRa { giu_ten: true, ..Default::default() };
        assert_eq!(ten_file("{hoso}.{n}", pdf, 1, 1, &giu), "4766.PDF", "1 văn bản: giữ đúng tên gốc");
        assert_eq!(ten_file("{hoso}.{n}", pdf, 1, 2, &giu), "4766.1.pdf");
    }

    #[test]
    fn ke_hoach_bao_trung_ten_khi_don_chung_va_ghi_de_goc() {
        let nguon = Path::new("/khong_co/mau2");
        let ds = [hs("/khong_co/mau2/HOP 462/4766.pdf", 2), hs("/khong_co/mau2/HOP 463/4766.pdf", 1)];
        let dr = DauRa { ghi_ra: GhiRa::DonChung, ..Default::default() };
        let kh = lap_ke_hoach(nguon, Ok(Path::new("/khong_co/ra")), &ds, "{hoso}.{n}", &dr);
        assert_eq!((kh.so_trung, kh.so_file), (2, 2));
        assert_eq!(kh.ten_trung.as_deref(), Some("4766"));
        assert!(kh.co_loi());
        let kh = lap_ke_hoach(nguon, Ok(Path::new("/khong_co/ra")), &ds, "{thumuc}_{hoso}.{n}", &dr);
        assert!(!kh.co_loi());
        assert!(kh.thu_muc_moi.contains(Path::new("/khong_co/ra")));

        let mot = [hs("/khong_co/mau2/HOP 462/4766.pdf", 1)];
        let ghi_de = DauRa { ghi_ra: GhiRa::GhiDe, giu_ten: true, ..Default::default() };
        assert_eq!(lap_ke_hoach(nguon, Ok(nguon), &mot, "{hoso}.{n}", &ghi_de).file[0].trang_thai, TrangThai::GhiDeGoc);
        let canh = DauRa { ghi_ra: GhiRa::CanhGoc, giu_ten: true, ..Default::default() };
        let kh = lap_ke_hoach(nguon, Ok(nguon), &mot, "{hoso}.{n}", &canh);
        assert_eq!((kh.file[0].trang_thai, kh.so_se_hoi), (TrangThai::SeHoi, 1));
        assert!(lap_ke_hoach(nguon, Ok(nguon), &mot, "{hoso}", &canh).thieu_n);
    }
}
