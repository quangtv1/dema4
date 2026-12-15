//! "Làm tiếp gần đây": mỗi chức năng giữ tối đa 10 thư mục / file vừa làm (gộp hai loại; chức năng + tình trạng lúc rời
//! màn), Trang chủ và menu Tệp tin chỉ hiện 5 dòng mới nhất,
//! lưu ở `<gốc dữ liệu>/gan_day.json` — mỗi máy riêng, không vào gói Xuất phiên. File hỏng → danh sách rỗng; mục
//! hỏng bỏ qua; mục của chức năng bản này không biết (bản mới hơn ghi) không hiện nhưng giữ nguyên khi ghi lại.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Số dòng tối đa mỗi chức năng (thư mục + file gộp) giữ lại và hiện ở màn đầu của chức năng.
pub const TOI_DA_CHUC_NANG: usize = 10;
/// Số dòng mới nhất hiện ở Trang chủ và menu Tệp tin › Gần đây.
pub const TOI_DA_TOM: usize = 5;
/// 8 chức năng × `TOI_DA_CHUC_NANG`: danh sách lưu trên máy không bao giờ dài hơn.
pub const TOI_DA_LUU: usize = 80;
const TEN_FILE: &str = "gan_day.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChucNang {
    Dem,
    Tach,
    MucLuc,
    BocTach,
    XoaGhim,
    ScanCanon,
    #[serde(rename = "ky_so")]
    KySo,
    #[serde(rename = "dong_goi")]
    DongGoi,
}

/// Loại đầu vào của một dòng: thư mục hay file (PDF / bảng biên mục).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loai {
    ThuMuc,
    File,
}

/// Tình trạng lúc rời màn: chữ + thanh tiến độ (khi `tong > 0`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TinhTrang {
    pub chu: String,
    #[serde(default)]
    pub xong: u32,
    #[serde(default)]
    pub tong: u32,
    /// Có lỗi (thanh tiến độ tô cam).
    #[serde(default)]
    pub loi: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MucGanDay {
    pub cn: ChucNang,
    /// Thư mục (Đếm, Tách, Bóc tách, thư mục đích của Scan Canon) hoặc file biên mục (Mục lục).
    pub duong_dan: String,
    /// Bóc tách: loại tài liệu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loai: Option<String>,
    /// Mục lục: mẫu (số mẫu có sẵn hoặc đường dẫn mẫu riêng), sheet, dòng tiêu đề.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mau: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dong_tieu_de: Option<u32>,
    /// Bóc tách mở từ kho đám mây: kho + bucket + thư mục (không có khoá; `duong_dan` là bộ đệm trên máy).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kho: Option<crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho>,
    /// Bóc tách: file Excel kết quả đã ghi (mở lại thì ghi tiếp vào đúng file này).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excel: Option<String>,
    /// Bóc tách: Google Sheet đã ghi (link, tab) — mở lại thì ghi tiếp / Kéo về đúng Sheet này.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_sheet: Option<(String, String)>,
    /// Bóc tách: mã profile đã dùng — mở lại thì chạy đúng profile này (mô hình, Sheet, thư mục Excel), không về profile mặc định.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub tinh: TinhTrang,
    /// Lúc ghi (unix ms).
    pub luc: u64,
}

impl MucGanDay {
    pub fn moi(cn: ChucNang, duong_dan: impl Into<String>, tinh: TinhTrang) -> Self {
        MucGanDay { cn, duong_dan: duong_dan.into(), loai: None, mau: None, sheet: None, dong_tieu_de: None, kho: None, excel: None, link_sheet: None, profile: None, tinh, luc: bay_gio_ms() }
    }

    /// Cùng chức năng + cùng thư mục / file → cùng 1 dòng. So theo khoá thư mục dữ liệu (chuẩn hoá đường dẫn, NFC,
    /// hoa/thường trên Windows) — `D:\HS` và `d:\hs\` là 1 dòng.
    pub fn trung(&self, khac: &MucGanDay) -> bool {
        use crate::chung::du_lieu_an::thu_muc_an;
        self.cn == khac.cn && thu_muc_an(Path::new(self.duong_dan.trim())) == thu_muc_an(Path::new(khac.duong_dan.trim()))
    }

    /// Mục lục luôn là file biên mục; Xóa ghim và Ký số là file khi đường dẫn là PDF (mở đúng 1 file), còn lại là thư mục.
    pub fn loai(&self) -> Loai {
        match self.cn {
            ChucNang::MucLuc => Loai::File,
            ChucNang::XoaGhim | ChucNang::KySo if self.duong_dan.trim().to_lowercase().ends_with(".pdf") => Loai::File,
            _ => Loai::ThuMuc,
        }
    }

    /// (thư mục cha, tên cuối) — tách theo cả `/` và `\` (đường dẫn Windows / ổ mạng như nhau trên mọi máy).
    fn tach_ten(&self) -> (&str, &str) {
        let p = self.duong_dan.trim().trim_end_matches(['/', '\\']);
        p.rfind(['/', '\\']).map_or(("", p), |i| (&p[..i], &p[i + 1..]))
    }

    /// Tên hiện đậm: tên thư mục / file cuối đường dẫn.
    pub fn ten(&self) -> String {
        self.tach_ten().1.to_string()
    }

    /// Thư mục cha (dòng mờ dưới tên).
    pub fn cha(&self) -> String {
        self.tach_ten().0.to_string()
    }
}

pub fn bay_gio_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn file_mac_dinh() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE)
}

fn doc_tho(p: &Path) -> Vec<serde_json::Value> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Vec<serde_json::Value>>(&b).ok()).unwrap_or_default()
}

/// Đọc danh sách (mới nhất trước) từng mục: thiếu / hỏng → rỗng; mục hỏng hoặc chức năng lạ → bỏ qua.
pub fn doc(p: &Path) -> Vec<MucGanDay> {
    let mut ds: Vec<MucGanDay> = doc_tho(p).into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    ds.truncate(TOI_DA_LUU);
    ds
}

/// Mục của chức năng bản này không biết (có `cn` là chuỗi lạ) — giữ nguyên để ghi lại.
pub fn doc_la(p: &Path) -> Vec<serde_json::Value> {
    let mut la: Vec<serde_json::Value> = doc_tho(p)
        .into_iter()
        .filter(|v| v["cn"].as_str().is_some_and(|c| serde_json::from_value::<ChucNang>(serde_json::Value::String(c.into())).is_err()))
        .collect();
    la.truncate(TOI_DA_LUU);
    la
}

/// Ghi danh sách + các mục lạ (giữ nguyên, sau các mục bản này biết).
pub fn ghi_kem(p: &Path, ds: &[MucGanDay], la: &[serde_json::Value]) -> std::io::Result<()> {
    let mut v: Vec<serde_json::Value> = ds.iter().filter_map(|m| serde_json::to_value(m).ok()).collect();
    v.extend(la.iter().cloned());
    let json = serde_json::to_vec_pretty(&v).map_err(std::io::Error::other)?;
    crate::chung::ghi_file::ghi_an_toan(p, json)
}

/// Đưa `muc` lên đầu (thay dòng cùng chức năng + đường dẫn), mỗi chức năng giữ tối đa 10 dòng mới nhất.
pub fn them(ds: &mut Vec<MucGanDay>, mut muc: MucGanDay) {
    // Phiên này chưa biết nơi ghi kết quả (vd mở thư mục bằng profile, chưa bóc): giữ file Excel / Google Sheet đã nhớ
    // của dòng cũ, không xoá mất liên kết "Mở Excel" / "Mở GSheet"
    if let Some(cu) = ds.iter().find(|m| m.trung(&muc)) {
        if muc.excel.is_none() {
            muc.excel = cu.excel.clone();
        }
        if muc.link_sheet.is_none() {
            muc.link_sheet = cu.link_sheet.clone();
        }
    }
    ds.retain(|m| !m.trung(&muc));
    ds.insert(0, muc);
    let mut dem: Vec<(ChucNang, usize)> = Vec::new();
    ds.retain(|m| match dem.iter_mut().find(|d| d.0 == m.cn) {
        Some(d) => {
            d.1 += 1;
            d.1 <= TOI_DA_CHUC_NANG
        }
        None => {
            dem.push((m.cn, 1));
            true
        }
    });
}

/// Một dòng của khối "Gần đây" ở màn đầu chức năng: vị trí trong danh sách chung + còn trên máy không.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DongGan {
    pub i: usize,
    pub mat: bool,
}

/// Tối đa 10 dòng gần nhất của chức năng `cn` (thư mục + file gộp, mới nhất trước); `mat[i]` chưa biết = còn.
pub fn dong_cua(ds: &[MucGanDay], mat: &[bool], cn: ChucNang) -> Vec<DongGan> {
    ds.iter().enumerate().filter(|(_, m)| m.cn == cn).take(TOI_DA_CHUC_NANG).map(|(i, _)| DongGan { i, mat: mat.get(i).copied().unwrap_or(false) }).collect()
}

/// Giữ các dòng đúng loại (`None` = tất cả), nguyên thứ tự.
pub fn loc_loai(dong: &[DongGan], ds: &[MucGanDay], loai: Option<Loai>) -> Vec<DongGan> {
    dong.iter().copied().filter(|d| loai.is_none_or(|l| ds[d.i].loai() == l)).collect()
}

/// (số thư mục, số file) của `dong` — số hiện ở bộ lọc.
pub fn dem_loai(dong: &[DongGan], ds: &[MucGanDay]) -> (usize, usize) {
    let file = dong.iter().filter(|d| ds[d.i].loai() == Loai::File).count();
    (dong.len() - file, file)
}

/// "vừa xong", "5 phút trước", "2 giờ trước", "hôm qua", "3 ngày trước", rồi ngày.
pub fn thoi_gian_tuong_doi(luc: u64, bay_gio: u64) -> String {
    let phut = bay_gio.saturating_sub(luc) / 60_000;
    match phut {
        0 => "vừa xong".into(),
        1..=59 => format!("{phut} phút trước"),
        60..=1439 => format!("{} giờ trước", phut / 60),
        1440..=2879 => "hôm qua".into(),
        2880..=10079 => format!("{} ngày trước", phut / 1440),
        _ => {
            use chrono::TimeZone;
            chrono::Local.timestamp_millis_opt(luc as i64).single().map_or_else(String::new, |t| t.format("%d/%m/%Y").to_string())
        }
    }
}

/// Số có dấu chấm ngăn nghìn kiểu Việt Nam (1.204).
pub fn so(n: usize) -> String {
    let s = n.to_string();
    let mut kq = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            kq.push('.');
        }
        kq.push(c);
    }
    kq
}

/// Danh sách của App: ghi file sau mỗi thay đổi; `mat[i]` = đường dẫn dòng i không còn (kiểm ở luồng nền — ổ mạng /
/// Drive chưa gắn có thể chậm; chưa có kết quả thì vẽ dòng bình thường).
#[derive(Default)]
pub struct DanhSach {
    /// `None` (test) = chỉ giữ trong bộ nhớ, không đọc / ghi file.
    file: Option<PathBuf>,
    pub ds: Vec<MucGanDay>,
    /// Mục của chức năng bản này không biết — không hiện, giữ nguyên khi ghi.
    la: Vec<serde_json::Value>,
    pub mat: Vec<bool>,
    phien: u64,
    phien_mat: u64,
    kiem: Option<std::sync::mpsc::Receiver<(u64, Vec<bool>)>>,
}

impl DanhSach {
    pub fn mac_dinh() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let f = file_mac_dinh();
        DanhSach { ds: doc(&f), la: doc_la(&f), file: Some(f), phien: 1, ..Default::default() }
    }

    fn doi(&mut self) {
        self.phien += 1;
        // Thứ tự dòng đổi → cờ cũ không còn đúng dòng: coi như chưa biết (vẽ bình thường) tới khi kiểm xong
        self.mat.clear();
        if let Some(f) = &self.file {
            let _ = ghi_kem(f, &self.ds, &self.la);
        }
    }

    pub fn them(&mut self, muc: MucGanDay) {
        them(&mut self.ds, muc);
        self.doi();
    }

    pub fn xoa(&mut self, i: usize) {
        if i < self.ds.len() {
            self.ds.remove(i);
            self.doi();
        }
    }

    pub fn xoa_het(&mut self) {
        self.ds.clear();
        self.doi();
    }

    /// "Chọn lại…" thư mục / file của dòng i (đã đổi chỗ / đổi tên).
    pub fn doi_duong_dan(&mut self, i: usize, p: &Path) {
        if let Some(m) = self.ds.get(i).cloned() {
            self.ds.remove(i);
            them(&mut self.ds, MucGanDay { duong_dan: p.display().to_string(), luc: bay_gio_ms(), ..m });
            self.doi();
        }
    }

    /// Kiểm lại thư mục còn không (vào Trang chủ: ổ mạng / Drive có thể vừa gắn lại).
    pub fn kiem_lai(&mut self) {
        self.phien += 1;
    }

    /// Dòng cùng chức năng + đường dẫn với `muc` (vị trí có thể đã đổi trong lúc hộp chọn đang mở).
    pub fn tim(&self, muc: &MucGanDay) -> Option<usize> {
        self.ds.iter().position(|m| m.trung(muc))
    }

    pub fn mat(&self, i: usize) -> bool {
        self.mat.get(i).copied().unwrap_or(false)
    }

    /// Gọi mỗi khung hình: danh sách đổi → kiểm lại `exists()` ở luồng nền (chỉ ≤ 5 đường dẫn).
    pub fn cap_nhat_mat(&mut self, ctx: &eframe::egui::Context) {
        if let Some(n) = &self.kiem {
            match n.try_recv() {
                Ok((phien, mat)) => {
                    self.kiem = None;
                    if phien == self.phien {
                        self.mat = mat;
                        self.phien_mat = phien;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.kiem = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
            }
        }
        if self.phien_mat != self.phien && self.kiem.is_none() {
            let (gui, nhan) = std::sync::mpsc::channel();
            let (phien, ds): (u64, Vec<PathBuf>) = (self.phien, self.ds.iter().map(|m| PathBuf::from(m.duong_dan.trim())).collect());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = gui.send((phien, ds.iter().map(|p| !p.exists()).collect()));
                ctx.request_repaint();
            });
            self.kiem = Some(nhan);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muc(cn: ChucNang, p: &str) -> MucGanDay {
        MucGanDay::moi(cn, p, TinhTrang { chu: p.into(), ..Default::default() })
    }

    #[test]
    fn them_lai_khong_biet_noi_ghi_thi_giu_excel_va_sheet_cu() {
        let mut ds = Vec::new();
        let mut a = muc(ChucNang::BocTach, "/a");
        a.excel = Some("/a_boc_tach.xlsx".into());
        a.link_sheet = Some(("https://s".into(), "tab".into()));
        them(&mut ds, a);
        them(&mut ds, muc(ChucNang::BocTach, "/a"));
        assert_eq!((ds.len(), ds[0].excel.as_deref(), ds[0].link_sheet.as_ref().map(|l| l.1.as_str())), (1, Some("/a_boc_tach.xlsx"), Some("tab")));
        let mut b = muc(ChucNang::BocTach, "/a");
        b.excel = Some("/moi.xlsx".into());
        them(&mut ds, b);
        assert_eq!(ds[0].excel.as_deref(), Some("/moi.xlsx"), "biết file mới thì thay");
    }

    #[test]
    fn them_giu_10_moi_nhat_gop_trung_dua_len_dau() {
        let mut ds = vec![];
        for i in 0..11 {
            them(&mut ds, muc(ChucNang::Tach, &format!("/a/{i}")));
        }
        assert_eq!(ds.iter().map(|m| m.duong_dan.as_str()).collect::<Vec<_>>(), ["/a/10", "/a/9", "/a/8", "/a/7", "/a/6", "/a/5", "/a/4", "/a/3", "/a/2", "/a/1"]);
        them(&mut ds, muc(ChucNang::Tach, "/a/3/"));
        if cfg!(windows) {
            them(&mut ds, muc(ChucNang::Tach, "/A/3"));
            assert_eq!(ds.len(), 10, "Windows: khác hoa/thường vẫn 1 dòng");
        }
        assert_eq!((ds.len(), ds[0].duong_dan.as_str(), ds[1].duong_dan.as_str()), (10, "/a/3/", "/a/10"), "cùng thư mục → 1 dòng, lên đầu");
        them(&mut ds, muc(ChucNang::BocTach, "/a/5"));
        assert_eq!((ds[0].cn, ds[1].duong_dan.as_str(), ds.len()), (ChucNang::BocTach, "/a/3/", 11), "khác chức năng → dòng riêng, không đẩy dòng của chức năng khác");
    }

    #[test]
    fn them_giu_10_moi_nhat_moi_chuc_nang_gop_thu_muc_va_file() {
        let mut ds = vec![];
        for i in 0..7 {
            them(&mut ds, muc(ChucNang::XoaGhim, &format!("/t/{i}")));
        }
        for i in 0..6 {
            them(&mut ds, muc(ChucNang::XoaGhim, &format!("/t/{i}.PDF")));
            them(&mut ds, muc(ChucNang::MucLuc, &format!("/b/{i}.xlsx")));
        }
        let dem = |cn| ds.iter().filter(|m| m.cn == cn).count();
        assert_eq!((dem(ChucNang::XoaGhim), dem(ChucNang::MucLuc)), (10, 6), "chức năng khác không bị cắt");
        let xg: Vec<&str> = ds.iter().filter(|m| m.cn == ChucNang::XoaGhim).map(|m| m.duong_dan.as_str()).collect();
        assert_eq!(xg, ["/t/5.PDF", "/t/4.PDF", "/t/3.PDF", "/t/2.PDF", "/t/1.PDF", "/t/0.PDF", "/t/6", "/t/5", "/t/4", "/t/3"], "10 mục mới nhất, gộp thư mục và file");
    }

    #[test]
    fn file_cu_5_thu_muc_5_file_doc_du_khong_mat() {
        let d = std::env::temp_dir().join(format!("dema4_gan_day_cu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(TEN_FILE);
        let mut v = vec![];
        for i in 0..5 {
            v.push(serde_json::json!({ "cn": "XoaGhim", "duong_dan": format!("/t/{i}"), "tinh": { "chu": "x" }, "luc": 100 - i }));
            v.push(serde_json::json!({ "cn": "XoaGhim", "duong_dan": format!("/t/{i}.pdf"), "tinh": { "chu": "x" }, "luc": 90 - i }));
            v.push(serde_json::json!({ "cn": "Dem", "duong_dan": format!("/d/{i}"), "tinh": { "chu": "x" }, "luc": 80 - i }));
        }
        std::fs::write(&f, serde_json::Value::Array(v).to_string()).unwrap();
        let mut ds = DanhSach { ds: doc(&f), la: doc_la(&f), file: Some(f.clone()), phien: 1, ..Default::default() };
        assert_eq!(ds.ds.len(), 15, "đọc đủ, không mất mục");
        ds.them(muc(ChucNang::XoaGhim, "/t/moi"));
        assert_eq!(ds.ds.iter().filter(|m| m.cn == ChucNang::XoaGhim).count(), 10);
        assert_eq!(ds.ds.iter().filter(|m| m.cn == ChucNang::Dem).count(), 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dong_cua_loc_theo_chuc_nang_va_loai() {
        let mut ds = vec![];
        for i in 0..8 {
            them(&mut ds, muc(ChucNang::XoaGhim, &format!("/t/{i}")));
            them(&mut ds, muc(ChucNang::XoaGhim, &format!("/t/{i}.pdf")));
            them(&mut ds, muc(ChucNang::Dem, &format!("/d/{i}")));
        }
        let mat: Vec<bool> = ds.iter().map(|m| m.duong_dan == "/t/7.pdf").collect();
        let ten = |v: &[DongGan]| v.iter().map(|d| ds[d.i].duong_dan.clone()).collect::<Vec<_>>();
        let dong = dong_cua(&ds, &mat, ChucNang::XoaGhim);
        assert_eq!(ten(&dong), ["/t/7.pdf", "/t/7", "/t/6.pdf", "/t/6", "/t/5.pdf", "/t/5", "/t/4.pdf", "/t/4", "/t/3.pdf", "/t/3"], "tối đa 10, mới nhất trước, gộp loại");
        assert!(dong[0].mat && dong[1..].iter().all(|d| !d.mat), "cờ mất đúng chỉ số dòng");
        assert_eq!(dong_cua(&ds, &[], ChucNang::Dem).len(), 8, "thiếu cờ mất → coi như còn");
        assert!(dong_cua(&ds, &[], ChucNang::Tach).is_empty());
        let file = loc_loai(&dong, &ds, Some(Loai::File));
        assert_eq!(ten(&file), ["/t/7.pdf", "/t/6.pdf", "/t/5.pdf", "/t/4.pdf", "/t/3.pdf"]);
        assert_eq!(ten(&loc_loai(&dong, &ds, Some(Loai::ThuMuc))), ["/t/7", "/t/6", "/t/5", "/t/4", "/t/3"]);
        assert_eq!(loc_loai(&dong, &ds, None), dong);
        assert_eq!(dem_loai(&dong, &ds), (5, 5));
        assert_eq!(muc(ChucNang::MucLuc, "/x/a.xlsx").loai(), Loai::File);
    }

    #[test]
    fn doc_ghi_file_hong_thi_rong() {
        let d = std::env::temp_dir().join(format!("dema4_gan_day_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(TEN_FILE);
        assert!(doc(&p).is_empty(), "chưa có file");
        let mut m = muc(ChucNang::BocTach, "/x/HS");
        m.loai = Some("Văn bản".into());
        let ds = vec![m, muc(ChucNang::Dem, "/y")];
        ghi_kem(&p, &ds, &[]).unwrap();
        assert_eq!(doc(&p), ds);
        std::fs::write(&p, "{hỏng").unwrap();
        assert!(doc(&p).is_empty(), "file hỏng → rỗng");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn muc_scan_canon_ghi_doc_lai_la_thu_muc_va_toi_da_luu_du_6_chuc_nang() {
        let d = std::env::temp_dir().join(format!("dema4_gan_day_sc_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(TEN_FILE);
        let m = muc(ChucNang::ScanCanon, "/x/Scan_2026");
        assert_eq!(m.loai(), Loai::ThuMuc);
        ghi_kem(&p, &[m.clone()], &[]).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"ScanCanon\""));
        assert_eq!(doc(&p), [m]);
        assert!(doc_la(&p).is_empty(), "bản này biết Scan Canon");
        assert_eq!(TOI_DA_LUU, 8 * TOI_DA_CHUC_NANG);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn danh_sach_xoa_doi_duong_dan_kiem_mat() {
        let d = std::env::temp_dir().join(format!("dema4_gan_day_ds_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(TEN_FILE);
        let mut ds = DanhSach { file: Some(f.clone()), phien: 1, ..Default::default() };
        ds.them(muc(ChucNang::Tach, &d.display().to_string()));
        ds.them(muc(ChucNang::Dem, "/khong/co/thu_muc"));
        assert_eq!(doc(&f).len(), 2, "ghi file sau mỗi thay đổi");
        let ctx = eframe::egui::Context::default();
        let t = std::time::Instant::now();
        while ds.phien_mat != ds.phien {
            assert!(t.elapsed() < std::time::Duration::from_secs(5));
            ds.cap_nhat_mat(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(ds.mat, [true, false], "dòng đầu (Đếm) không còn thư mục");
        ds.doi_duong_dan(0, &d);
        assert_eq!((ds.ds[0].cn, ds.ds[0].duong_dan.as_str()), (ChucNang::Dem, d.to_str().unwrap()));
        assert!(!ds.mat(0) && ds.mat.is_empty(), "đổi thứ tự → bỏ cờ cũ (không làm mờ / Chọn lại nhầm dòng) tới khi kiểm lại");
        ds.xoa(1);
        assert_eq!(doc(&f).len(), 1);
        ds.xoa_het();
        assert!(doc(&f).is_empty() && ds.ds.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ten_cha_thoi_gian_so() {
        let m = muc(ChucNang::Tach, "/a/b/HS_2024/");
        assert_eq!((m.ten().as_str(), m.cha().as_str()), ("HS_2024", "/a/b"));
        let w = muc(ChucNang::Tach, r"D:\SoHoa\HS_2024\");
        assert_eq!((w.ten().as_str(), w.cha().as_str()), ("HS_2024", r"D:\SoHoa"), "đường dẫn Windows tách đúng trên mọi máy");
        let t = 1_000_000_000_000;
        assert_eq!(thoi_gian_tuong_doi(t, t + 30_000), "vừa xong");
        assert_eq!(thoi_gian_tuong_doi(t, t + 5 * 60_000), "5 phút trước");
        assert_eq!(thoi_gian_tuong_doi(t, t + 2 * 3_600_000), "2 giờ trước");
        assert_eq!(thoi_gian_tuong_doi(t, t + 30 * 3_600_000), "hôm qua");
        assert_eq!(thoi_gian_tuong_doi(t, t + 3 * 86_400_000), "3 ngày trước");
        assert!(thoi_gian_tuong_doi(t, t + 30 * 86_400_000).contains('/'));
        assert_eq!((so(7).as_str(), so(1204).as_str(), so(1234567).as_str()), ("7", "1.204", "1.234.567"));
    }

    #[test]
    fn muc_chuc_nang_la_cua_ban_moi_bi_bo_qua_khi_doc_va_giu_nguyen_khi_ghi() {
        let d = std::env::temp_dir().join(format!("dema4_gan_day_la_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(TEN_FILE);
        let la = serde_json::json!({ "cn": "ChucNangMoi", "duong_dan": "/x/ho_so", "tinh": { "chu": "3/10" }, "luc": 5, "them": true });
        let cu = serde_json::json!([la, { "cn": "Tach", "duong_dan": "/x/tach", "tinh": { "chu": "ok" }, "luc": 4 }, "hỏng"]);
        std::fs::write(&f, cu.to_string()).unwrap();
        let mut ds = DanhSach { ds: doc(&f), la: doc_la(&f), file: Some(f.clone()), phien: 1, ..Default::default() };
        assert_eq!(ds.ds.iter().map(|m| m.duong_dan.as_str()).collect::<Vec<_>>(), ["/x/tach"], "mục lạ / hỏng không làm rỗng cả danh sách");
        ds.them(muc(ChucNang::Dem, "/x/dem"));
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        let v = v.as_array().unwrap();
        assert_eq!(v.len(), 3);
        assert!(v.contains(&la), "mục của bản mới giữ nguyên khi bản này ghi lại");
        ds.xoa_het();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!([la]), "Xoá hết chỉ xoá mục bản này hiện ra");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn ky_so_gan_day_gom_theo_chuc_nang_ma_json_ky_so_va_file_cu_van_doc_duoc() {
        let mut ds = vec![];
        for i in 0..12 {
            them(&mut ds, muc(ChucNang::KySo, &format!("/ks/{i}")));
        }
        them(&mut ds, muc(ChucNang::Dem, "/dem/1"));
        let ks: Vec<&str> = ds.iter().filter(|m| m.cn == ChucNang::KySo).map(|m| m.duong_dan.as_str()).collect();
        assert_eq!(ks.len(), TOI_DA_CHUC_NANG, "Ký số cũng giữ 10 dòng mới nhất");
        assert_eq!(ks[0], "/ks/11");
        assert!(ds.iter().any(|m| m.cn == ChucNang::Dem), "chức năng khác không bị cắt");
        assert_eq!(dong_cua(&ds, &[], ChucNang::KySo).len(), 10);
        assert!(TOI_DA_LUU >= 8 * TOI_DA_CHUC_NANG, "đủ chỗ cho 8 chức năng × 10 dòng");
        // Mã JSON của chức năng là `ky_so`; dòng Ký số có đuôi .pdf là loại File như Xóa ghim
        let m = muc(ChucNang::KySo, "/ks/a.pdf");
        assert_eq!(serde_json::to_value(&m).unwrap()["cn"], "ky_so");
        assert_eq!(m.loai(), Loai::File);
        assert_eq!(muc(ChucNang::KySo, "/ks/thu_muc").loai(), Loai::ThuMuc);
        let d = std::env::temp_dir().join(format!("dema4_gan_day_ky_so_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("gan_day.json");
        // File của bản 2.9.0 (không có Ký số) vẫn đọc đủ; mục ky_so đọc được và không làm mất mục khác
        std::fs::write(&f, serde_json::json!([{"cn": "Dem", "duong_dan": "/a", "tinh": {"chu": "x"}, "luc": 1}]).to_string()).unwrap();
        assert_eq!(doc(&f).len(), 1);
        let mut ds2 = DanhSach { ds: doc(&f), la: doc_la(&f), file: Some(f.clone()), phien: 1, ..Default::default() };
        ds2.them(muc(ChucNang::KySo, "/ks/moi"));
        let ghi = doc(&f);
        assert_eq!(ghi.len(), 2);
        assert!(ghi.iter().any(|m| m.cn == ChucNang::KySo && m.duong_dan == "/ks/moi") && ghi.iter().any(|m| m.cn == ChucNang::Dem));
        let _ = std::fs::remove_dir_all(&d);
    }
}
