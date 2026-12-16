//! Cấu hình Ký số: khoá tiền tố `ky_so.` trong `.sohoa-sm.cfg`.
//!
//! Module chỉ có kiểu dữ liệu, mặc định, làm sạch và đổi qua lại giữa khoá và giá trị; việc đọc / ghi file do
//! `chung::cau_hinh` làm. Giá trị mặc định không được ghi ra file (giữ file gọn). Giá trị sai thì bỏ, về mặc định,
//! không bao giờ làm hỏng việc đọc cấu hình. Mã PIN không nằm ở đây (chỉ có cờ "Nhớ mã PIN").

use std::path::PathBuf;

use serde_json::{json, Value};

use super::hang_so::{appearance as ap, signing as k, stamp_image as si};
use super::pdf::hinh_hoc::{Anchor, Paper};
use super::pdf::khoi_chu_ky::{ImageLayout, PartBox, IMAGE_GAP_MAX, IMAGE_SHARE_MAX, IMAGE_SHARE_MIN};

/// Tiền tố của mọi khoá Ký số trong file cấu hình.
pub const TIEN_TO: &str = "ky_so.";

/// URL dấu thời gian mặc định (Ban Cơ yếu Chính phủ).
pub const TSA_MAC_DINH: &str = k::TSA_URL;

pub const SCALE_MIN: u32 = 40;
pub const SCALE_MAX: u32 = 200;
pub const MARGIN_X_MAX_MM: f64 = 100.0;
pub const MARGIN_Y_MAX_MM: f64 = 150.0;
/// Số mẫu tối đa giữ trong cấu hình.
pub const MAX_MAU: usize = 30;
/// Độ dài tối đa của lý do / nơi ký (ký tự).
pub const LY_DO_TOI_DA: usize = 200;
/// Độ dài tối đa của URL TSA.
const TSA_TOI_DA: usize = 500;
pub const SONG_SONG_KHOANG: (usize, usize) = (1, 8);

/// Kiểu hiển thị chữ ký.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignatureMode {
    /// Chữ ký ẩn.
    Hidden,
    /// Chỉ chữ "Ký bởi / Ngày ký".
    #[default]
    Text,
    /// Ảnh (dấu hoặc chữ ký tươi) và chữ.
    ImageAndText,
    /// Chỉ ảnh, phủ khung.
    Image,
}

impl SignatureMode {
    fn khoa(self) -> &'static str {
        match self {
            Self::Hidden => "an",
            Self::Text => "chu",
            Self::ImageAndText => "anh_chu",
            Self::Image => "anh",
        }
    }

    fn tu_khoa(v: &str) -> Option<Self> {
        Some(match v {
            "an" => Self::Hidden,
            "chu" => Self::Text,
            "anh_chu" => Self::ImageAndText,
            "anh" => Self::Image,
            _ => return None,
        })
    }
}

/// Loại chữ ký của lượt ký: mỗi lượt ra đúng một chữ ký (một chứng thư) trên mỗi văn bản.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignKind {
    /// Chữ ký chính: khung theo mẫu khổ giấy.
    #[default]
    Main,
    /// Ký nháy: mặc định một khung ở mọi trang.
    Initial,
}

/// Nơi ghi file đã ký.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputMode {
    /// Thư mục `<tên thư mục nguồn>_signed` bên trong thư mục người dùng đã chọn (`CauHinhKySo::thu_muc_dich`), giữ
    /// cấu trúc thư mục con và tên file như gốc. Chưa chọn thư mục đích (kể cả file cấu hình cũ ghi kiểu thư mục
    /// `_DaKySo`) thì coi như [`OutputMode::Beside`].
    Folder,
    /// Cạnh file gốc, tên có hậu tố.
    #[default]
    Beside,
    /// Thay file gốc bằng bản đã ký (người dùng chủ động chọn; không giữ bản sao file gốc).
    Overwrite,
}

impl OutputMode {
    fn khoa(self) -> &'static str {
        match self {
            Self::Folder => "thu_muc",
            Self::Beside => "canh_file",
            Self::Overwrite => "ghi_de",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

/// Trang đặt chữ ký của mẫu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagePick {
    First,
    #[default]
    Last,
    /// Mọi trang (ký nháy): một chữ ký, mỗi trang một khối hiển thị.
    All,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarginMm {
    /// Cách mép trái / phải (theo điểm neo).
    pub x: f64,
    /// Cách mép trên / dưới.
    pub y: f64,
}

impl Default for MarginMm {
    fn default() -> Self {
        Self { x: 15.0, y: 20.0 }
    }
}

/// Mẫu vị trí chữ ký theo khổ giấy: khi ký, mỗi file dùng mẫu khớp khổ trang đầu của nó.
#[derive(Debug, Clone, PartialEq)]
pub struct SignatureProfile {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub paper: Paper,
    pub orientation: Orientation,
    pub page: PagePick,
    pub anchor: Anchor,
    pub margin_mm: MarginMm,
    /// Cỡ khối so với cỡ chuẩn 170 × 30 pt (%), [`SCALE_MIN`]–[`SCALE_MAX`].
    pub scale: u32,
}

impl Default for SignatureProfile {
    fn default() -> Self {
        Self {
            id: "a4".into(),
            name: "Khổ A4".into(),
            is_default: true,
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            page: PagePick::Last,
            anchor: Anchor::Br,
            margin_mm: MarginMm::default(),
            scale: 100,
        }
    }
}

fn ten_kho(p: Paper) -> &'static str {
    match p {
        Paper::A1 => "A1",
        Paper::A2 => "A2",
        Paper::A3 => "A3",
        Paper::A4 => "A4",
        Paper::A5 => "A5",
    }
}

fn kho_tu_ten(v: &str) -> Option<Paper> {
    Some(match v {
        "A1" => Paper::A1,
        "A2" => Paper::A2,
        "A3" => Paper::A3,
        "A4" => Paper::A4,
        "A5" => Paper::A5,
        _ => return None,
    })
}

fn neo_ten(a: Anchor) -> &'static str {
    match a {
        Anchor::Tl => "tl",
        Anchor::Tc => "tc",
        Anchor::Tr => "tr",
        Anchor::Bl => "bl",
        Anchor::Bc => "bc",
        Anchor::Br => "br",
    }
}

fn neo_tu_ten(v: &str) -> Option<Anchor> {
    Some(match v {
        "tl" => Anchor::Tl,
        "tc" => Anchor::Tc,
        "tr" => Anchor::Tr,
        "bl" => Anchor::Bl,
        "bc" => Anchor::Bc,
        "br" => Anchor::Br,
        _ => return None,
    })
}

/// Mẫu mặc định: mọi khổ đặt dưới phải, trang cuối; lề và cỡ tăng theo khổ.
pub fn default_profiles() -> Vec<SignatureProfile> {
    let make = |id: &str, paper, orientation, (x, y), scale, is_default| SignatureProfile {
        id: id.into(),
        name: format!("Khổ {}", ten_kho(paper)),
        is_default,
        paper,
        orientation,
        page: PagePick::Last,
        anchor: Anchor::Br,
        margin_mm: MarginMm { x, y },
        scale,
    };
    vec![
        make("a4", Paper::A4, Orientation::Portrait, (15.0, 20.0), 100, true),
        make("a5", Paper::A5, Orientation::Portrait, (10.0, 12.0), 70, false),
        make("a3", Paper::A3, Orientation::Landscape, (20.0, 20.0), 130, false),
        make("a2", Paper::A2, Orientation::Landscape, (25.0, 25.0), 160, false),
        make("a1", Paper::A1, Orientation::Landscape, (30.0, 30.0), 200, false),
    ]
}

/// Mẫu cho trang có khổ `paper` (không nhận diện được thì `None`): khớp khổ và hướng, rồi khớp khổ, cuối cùng là
/// mẫu mặc định. Danh sách rỗng thì mẫu A4 mặc định.
pub fn pick_profile(profiles: &[SignatureProfile], paper: Option<Paper>, landscape: bool) -> SignatureProfile {
    let orientation = if landscape { Orientation::Landscape } else { Orientation::Portrait };
    paper
        .and_then(|p| {
            profiles
                .iter()
                .find(|x| x.paper == p && x.orientation == orientation)
                .or_else(|| profiles.iter().find(|x| x.paper == p))
        })
        .or_else(|| profiles.iter().find(|x| x.is_default))
        .or_else(|| profiles.first())
        .cloned()
        .unwrap_or_default()
}

/// Số file chuẩn bị song song mặc định theo số lõi của máy.
pub fn song_song_mac_dinh() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(k::MIN_PARALLELISM)
        .clamp(k::MIN_PARALLELISM, k::MAX_PARALLELISM)
}

/// `#RRGGBB`.
pub fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Trang đặt dấu mặc định khi mở thư mục.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrangMacDinh {
    /// Người dùng tự chọn trang khi đặt dấu (bấm vào trang nào thì dấu ở trang đó).
    #[default]
    TuChon,
    Cuoi,
    Dau,
}

/// Định dạng ngày giờ của dòng "Ngày ký" (giờ Việt Nam).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DinhDangNgay {
    /// `dd/MM/yyyy HH:mm:ss`
    NgayGioGiay,
    /// `dd/MM/yyyy HH:mm`
    NgayGio,
    /// `dd/MM/yyyy HH:mm:ss.fff`
    NgayGioMiligiay,
    /// `dd/MM/yyyy`
    Ngay,
    /// `yyyy-MM-dd`
    IsoNgay,
    /// `yyyy-MM-ddTHH:mm:ss`
    IsoGio,
    /// `yyyy-MM-ddTHH:mm:ss.fff`
    IsoMiligiay,
    /// `dd.MM.yyyy HH:mm:ss` (mặc định, ví dụ `30.12.2022 10:32:34 +07:00`)
    #[default]
    ChamVn,
    /// `MM/dd/yyyy HH:mm:ss`
    MyNgayGio,
    /// `yyyy.MM.dd HH:mm:ss`
    ChamNgayGio,
}

impl DinhDangNgay {
    pub const TAT_CA: [Self; 10] = [
        Self::ChamVn,
        Self::IsoMiligiay,
        Self::IsoGio,
        Self::IsoNgay,
        Self::NgayGioGiay,
        Self::NgayGio,
        Self::NgayGioMiligiay,
        Self::Ngay,
        Self::MyNgayGio,
        Self::ChamNgayGio,
    ];

    /// Tên hiện trong danh sách chọn.
    pub fn ten(self) -> &'static str {
        match self {
            Self::NgayGioGiay => "dd/MM/yyyy HH:mm:ss",
            Self::NgayGio => "dd/MM/yyyy HH:mm",
            Self::NgayGioMiligiay => "dd/MM/yyyy HH:mm:ss.fff",
            Self::Ngay => "dd/MM/yyyy",
            Self::IsoNgay => "ISO (yyyy-MM-dd)",
            Self::IsoGio => "ISO (yyyy-MM-ddTHH:mm:ss)",
            Self::IsoMiligiay => "ISO (yyyy-MM-ddTHH:mm:ss.fff)",
            Self::MyNgayGio => "MM/dd/yyyy HH:mm:ss",
            Self::ChamNgayGio => "yyyy.MM.dd HH:mm:ss",
            Self::ChamVn => "dd.MM.yyyy HH:mm:ss",
        }
    }

    fn khoa(self) -> &'static str {
        match self {
            Self::NgayGioGiay => "ngay_gio_giay",
            Self::NgayGio => "ngay_gio",
            Self::NgayGioMiligiay => "ngay_gio_ms",
            Self::Ngay => "ngay",
            Self::IsoNgay => "iso_ngay",
            Self::IsoGio => "iso_gio",
            Self::IsoMiligiay => "iso_ms",
            Self::MyNgayGio => "my_ngay_gio",
            Self::ChamNgayGio => "cham_ngay_gio",
            Self::ChamVn => "cham_vn",
        }
    }

    fn tu_khoa(v: &str) -> Option<Self> {
        Self::TAT_CA.into_iter().find(|d| d.khoa() == v.trim())
    }

    /// Có phần giờ (chỉ khi đó mới ghi múi giờ).
    pub fn co_gio(self) -> bool {
        !matches!(self, Self::Ngay | Self::IsoNgay)
    }

    fn iso(self) -> bool {
        matches!(self, Self::IsoNgay | Self::IsoGio | Self::IsoMiligiay)
    }
}

/// Múi giờ ghi sau giờ ký.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MuiGio {
    Khong,
    /// `(GMT+7)`
    GmtNgoac,
    /// `GMT+7`
    Gmt,
    /// `+07:00` (mặc định)
    #[default]
    Lech,
    /// `(UTC+07:00)`
    UtcNgoac,
}

impl MuiGio {
    pub const TAT_CA: [Self; 5] = [Self::Lech, Self::GmtNgoac, Self::Gmt, Self::UtcNgoac, Self::Khong];

    /// Tên hiện trong danh sách chọn.
    pub fn ten(self) -> &'static str {
        match self {
            Self::Khong => "Không ghi",
            Self::GmtNgoac => "(GMT+7)",
            Self::Gmt => "GMT+7",
            Self::Lech => "+07:00",
            Self::UtcNgoac => "(UTC+07:00)",
        }
    }

    fn khoa(self) -> &'static str {
        match self {
            Self::Khong => "khong",
            Self::GmtNgoac => "gmt_ngoac",
            Self::Gmt => "gmt",
            Self::Lech => "lech",
            Self::UtcNgoac => "utc_ngoac",
        }
    }

    fn tu_khoa(v: &str) -> Option<Self> {
        Self::TAT_CA.into_iter().find(|m| m.khoa() == v.trim())
    }
}

/// Chữ ngày ký theo giờ Việt Nam: `unix` giây, `ms` phần nghìn giây (0–999). Định dạng không có giờ thì không ghi múi
/// giờ; ISO ghi liền `+07:00` (ví dụ `2026-12-16T11:03:24+07:00`), các định dạng khác cách một dấu cách.
pub fn chu_ngay_ky(unix: i64, ms: u32, dinh_dang: DinhDangNgay, mui: MuiGio) -> String {
    let (y, mo, d, h, mi, s) = super::pdf::doc::vietnam_parts(unix);
    let ms = ms.min(999);
    let ngay = match dinh_dang {
        DinhDangNgay::NgayGioGiay => format!("{d:02}/{mo:02}/{y:04} {h:02}:{mi:02}:{s:02}"),
        DinhDangNgay::NgayGio => format!("{d:02}/{mo:02}/{y:04} {h:02}:{mi:02}"),
        DinhDangNgay::NgayGioMiligiay => format!("{d:02}/{mo:02}/{y:04} {h:02}:{mi:02}:{s:02}.{ms:03}"),
        DinhDangNgay::Ngay => format!("{d:02}/{mo:02}/{y:04}"),
        DinhDangNgay::IsoNgay => format!("{y:04}-{mo:02}-{d:02}"),
        DinhDangNgay::IsoGio => format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}"),
        DinhDangNgay::IsoMiligiay => format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ms:03}"),
        DinhDangNgay::MyNgayGio => format!("{mo:02}/{d:02}/{y:04} {h:02}:{mi:02}:{s:02}"),
        DinhDangNgay::ChamNgayGio => format!("{y:04}.{mo:02}.{d:02} {h:02}:{mi:02}:{s:02}"),
        DinhDangNgay::ChamVn => format!("{d:02}.{mo:02}.{y:04} {h:02}:{mi:02}:{s:02}"),
    };
    if !dinh_dang.co_gio() || mui == MuiGio::Khong {
        return ngay;
    }
    let cach = if dinh_dang.iso() && mui == MuiGio::Lech { "" } else { " " };
    format!("{ngay}{cach}{}", mui.ten())
}

/// Cỡ khung dấu mặc định và khoảng cho phép (mm).
pub const DAU_CO_MAC_DINH_MM: (f64, f64) = (86.0, 33.0);
/// Cạnh dấu đỏ thật (mm): ảnh trong dấu xếp ngang mặc định chiếm đúng phần này của khung mặc định.
pub const DAU_THAT_MM: f64 = 33.0;
/// Tên mẫu dấu mặc định (trùng với các giá trị mặc định của cấu hình).
pub const MAU_DAU_MAC_DINH: &str = "Phê duyệt";
/// Số mẫu dấu tối đa và độ dài tên mẫu tối đa.
pub const MAU_DAU_TOI_DA: usize = 40;
pub const TEN_MAU_TOI_DA: usize = 40;
pub const DAU_CO_KHOANG_MM: (f64, f64) = (10.0, 300.0);

/// Bố cục tự do của dấu: ô của ảnh, ảnh thứ hai và chữ, theo tỉ lệ khung dấu (gốc trên trái).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoCucTuDo {
    pub anh: PartBox,
    pub anh2: PartBox,
    pub chu: PartBox,
    /// Các dòng chữ căn giữa theo chiều ngang trong ô chữ (không thì căn trái).
    pub chu_giua: bool,
}

impl BoCucTuDo {
    /// Kiểu "Chồng": chữ đè lên ảnh, cả hai phủ kín khung.
    pub const CHONG: Self = {
        let kin = PartBox { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        Self { anh: kin, anh2: PartBox { x: 0.62, y: 0.1, w: 0.36, h: 0.8 }, chu: kin, chu_giua: true }
    };
}

/// Các trường thông tin của dấu theo chỉ số cố định (chỉ số này dùng cho kiểu chữ từng đoạn [`KieuDoan`]): khoá lưu
/// cấu hình và tiêu đề in trong dấu.
pub const TRUONG: [(&str, &str); SO_DONG_THONG_TIN] =
    [("ky_boi", "Người ký"), ("chuc_vu", "Chức vụ"), ("co_quan", "Cơ quan"), ("ngay", "Thời gian ký"), ("ly_do", "Lý do"), ("email", "Email")];
/// Chỉ số trường Email trong [`TRUONG`].
pub const TRUONG_EMAIL: usize = 5;

/// Các trường thông tin hiện trong dấu và thứ tự in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DongHien {
    pub ky_boi: bool,
    pub chuc_vu: bool,
    pub co_quan: bool,
    pub ngay: bool,
    pub ly_do: bool,
    pub email: bool,
    /// Thứ tự in: hoán vị các chỉ số của [`TRUONG`].
    pub thu_tu: [u8; SO_DONG_THONG_TIN],
}

impl Default for DongHien {
    /// Người ký, Chức vụ, Email, Cơ quan, Thời gian ký (Lý do tắt).
    fn default() -> Self {
        Self { ky_boi: true, chuc_vu: true, co_quan: true, ngay: true, ly_do: false, email: true, thu_tu: Self::THU_TU_MAC_DINH }
    }
}

impl DongHien {
    pub const THU_TU_MAC_DINH: [u8; SO_DONG_THONG_TIN] = [0, 1, 5, 2, 3, 4];

    fn mang(&mut self) -> [&mut bool; SO_DONG_THONG_TIN] {
        [&mut self.ky_boi, &mut self.chuc_vu, &mut self.co_quan, &mut self.ngay, &mut self.ly_do, &mut self.email]
    }

    /// Trường chỉ số `i` (theo [`TRUONG`]) đang bật.
    pub fn bat(mut self, i: usize) -> bool {
        self.mang().get(i).is_some_and(|b| **b)
    }

    /// Ô bật / tắt của trường chỉ số `i`.
    pub fn bat_mut(&mut self, i: usize) -> &mut bool {
        let [a, b, c, d, e, f] = self.mang();
        [a, b, c, d, e, f].into_iter().nth(i).expect("chỉ số trường hợp lệ")
    }

    /// Số dòng đang bật.
    pub fn so_bat(mut self) -> usize {
        self.mang().into_iter().filter(|b| **b).count()
    }

    /// Đưa trường ở vị trí in `tu` sang vị trí `den`, các trường giữa dồn lại (như kéo thả).
    pub fn di_chuyen(&mut self, tu: usize, den: usize) {
        if tu < SO_DONG_THONG_TIN && den < SO_DONG_THONG_TIN {
            let mut v = self.thu_tu.to_vec();
            let x = v.remove(tu);
            v.insert(den, x);
            self.thu_tu.copy_from_slice(&v);
        }
    }

    /// Các trường theo thứ tự in, `!` trước trường đang tắt: `ky_boi,chuc_vu,email,co_quan,ngay,!ly_do`.
    fn khoa(self) -> String {
        self.thu_tu.iter().map(|&i| i as usize).map(|i| format!("{}{}", if self.bat(i) { "" } else { "!" }, TRUONG[i].0)).collect::<Vec<_>>().join(",")
    }

    /// Đọc danh sách trường ngăn bằng dấu phẩy (bản cũ chỉ liệt kê các trường bật). Trường không có trong danh sách thì
    /// tắt và xếp sau theo thứ tự mặc định; không còn trường nào bật thì `None`.
    fn tu_khoa(v: &str) -> Option<Self> {
        let mut d = Self { ky_boi: false, chuc_vu: false, co_quan: false, ngay: false, ly_do: false, email: false, thu_tu: [0; SO_DONG_THONG_TIN] };
        let mut thu_tu: Vec<u8> = Vec::with_capacity(SO_DONG_THONG_TIN);
        for x in v.split(',').map(str::trim) {
            let (tat, ten) = x.strip_prefix('!').map_or((false, x), |t| (true, t));
            let Some(i) = TRUONG.iter().position(|(k, _)| *k == ten) else { continue };
            if thu_tu.contains(&(i as u8)) {
                continue;
            }
            thu_tu.push(i as u8);
            *d.bat_mut(i) = !tat;
        }
        thu_tu.extend(Self::THU_TU_MAC_DINH.iter().filter(|i| !thu_tu.contains(i)).collect::<Vec<_>>());
        d.thu_tu.copy_from_slice(&thu_tu);
        (d.so_bat() > 0).then_some(d)
    }
}

/// Ô (tỉ lệ khung dấu, gốc trên trái) của từng phần đang hiện trong dấu; phần không hiện là `None`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ODau {
    pub anh: Option<PartBox>,
    pub anh2: Option<PartBox>,
    pub chu: Option<PartBox>,
    pub chu_giua: bool,
}

fn o_ra_chu(o: PartBox) -> String {
    format!("{:.4},{:.4},{:.4},{:.4}", o.x, o.y, o.w, o.h)
}

fn o_tu_chu(v: &str) -> Option<PartBox> {
    let so: Vec<f64> = v.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
    match so[..] {
        [x, y, w, h] => PartBox { x, y, w, h }.clean(),
        _ => None,
    }
}

/// Kiểu chữ của một đoạn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KieuChu {
    pub dam: bool,
    pub nghieng: bool,
    /// In hoa toàn bộ chữ của đoạn.
    pub hoa: bool,
}

/// Số trường thông tin (xem [`TRUONG`]) và số đoạn mỗi dòng (tiêu đề, thông tin).
pub const SO_DONG_THONG_TIN: usize = 6;
pub const SO_DOAN_MOI_DONG: usize = 2;

/// Kiểu chữ riêng của từng đoạn trong cụm thông tin: `[trường][0 = tiêu đề như "Người ký:", 1 = thông tin lấy từ
/// chứng thư]`, trường theo chỉ số của [`TRUONG`] (không theo thứ tự in). `None` = theo kiểu chung của cả cụm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KieuDoan(pub [[Option<KieuChu>; SO_DOAN_MOI_DONG]; SO_DONG_THONG_TIN]);

impl KieuDoan {
    /// Mười ký tự, mỗi đoạn một ký tự: `-` theo kiểu chung, `t` thường, `d` đậm, `n` nghiêng, `b` đậm nghiêng; chữ
    /// hoa (`T`, `D`, `N`, `B`) khi đoạn in hoa.
    fn khoa(self) -> String {
        self.0
            .iter()
            .flatten()
            .map(|k| match k {
                None => '-',
                Some(k) => {
                    let c = match (k.dam, k.nghieng) {
                        (false, false) => 't',
                        (true, false) => 'd',
                        (false, true) => 'n',
                        (true, true) => 'b',
                    };
                    if k.hoa { c.to_ascii_uppercase() } else { c }
                }
            })
            .collect()
    }

    fn tu_khoa(v: &str) -> Option<Self> {
        let mut ky: Vec<char> = v.trim().chars().collect();
        // Bản cũ có 5 trường (chưa có Email): trường thêm sau theo kiểu chung
        if ky.len() == 5 * SO_DOAN_MOI_DONG {
            ky.resize(SO_DONG_THONG_TIN * SO_DOAN_MOI_DONG, '-');
        }
        if ky.len() != SO_DONG_THONG_TIN * SO_DOAN_MOI_DONG {
            return None;
        }
        let mut kq = Self::default();
        for (i, c) in ky.into_iter().enumerate() {
            let hoa = c.is_ascii_uppercase();
            kq.0[i / SO_DOAN_MOI_DONG][i % SO_DOAN_MOI_DONG] = match c.to_ascii_lowercase() {
                '-' => None,
                't' => Some(KieuChu { dam: false, nghieng: false, hoa }),
                'd' => Some(KieuChu { dam: true, nghieng: false, hoa }),
                'n' => Some(KieuChu { dam: false, nghieng: true, hoa }),
                'b' => Some(KieuChu { dam: true, nghieng: true, hoa }),
                _ => return None,
            };
        }
        Some(kq)
    }
}

fn dau_o_ra_chu(o: BoCucTuDo) -> String {
    format!("{};{};{};{}", o_ra_chu(o.anh), o_ra_chu(o.anh2), o_ra_chu(o.chu), if o.chu_giua { "giua" } else { "trai" })
}

fn dau_o_tu_chu(v: &str) -> Option<BoCucTuDo> {
    let p: Vec<&str> = v.split(';').collect();
    let [a, b, c, giua] = p[..] else { return None };
    Some(BoCucTuDo { anh: o_tu_chu(a)?, anh2: o_tu_chu(b)?, chu: o_tu_chu(c)?, chu_giua: giua.trim() == "giua" })
}

fn bo_cuc_ten(b: ImageLayout) -> &'static str {
    match b {
        ImageLayout::Left => "trai",
        ImageLayout::Right => "phai",
        ImageLayout::Top => "tren",
        ImageLayout::Bottom => "duoi",
    }
}

fn bo_cuc_tu_ten(v: &str) -> Option<ImageLayout> {
    Some(match v {
        "trai" => ImageLayout::Left,
        "phai" => ImageLayout::Right,
        "tren" => ImageLayout::Top,
        "duoi" => ImageLayout::Bottom,
        _ => return None,
    })
}

/// Một mẫu dấu: cả bộ thiết kế (cỡ khung, ảnh, bố cục, các dòng hiện, lý do, phông · cỡ · kiểu chữ) có tên, để chọn
/// nhanh ở popup "Thiết kế dấu" và ở cột phải.
#[derive(Debug, Clone, PartialEq)]
pub struct MauDau {
    pub ten: String,
    /// Kiểu hiển thị đặt khi chọn mẫu; đổi "Hiển thị" sau đó không tính là sửa mẫu.
    pub hien_thi: SignatureMode,
    pub co_mm: (f64, f64),
    /// Ảnh của mẫu (ảnh, ảnh thứ hai); `None` (mẫu đặt sẵn chưa cập nhật) = giữ ảnh người dùng đang có.
    pub anh: Option<(String, String)>,
    pub dau_o: Option<BoCucTuDo>,
    pub bo_cuc: ImageLayout,
    pub ty_le_anh: Option<u8>,
    pub khoang: Option<u8>,
    pub dong: DongHien,
    pub ly_do: String,
    pub font: String,
    pub co_chu: f64,
    pub chu_dam: bool,
    pub chu_nghieng: bool,
    pub kieu_doan: KieuDoan,
}

/// Các mẫu dấu đặt sẵn của ứng dụng; mẫu đầu trùng với mặc định của cấu hình.
pub fn mau_dau_san() -> Vec<MauDau> {
    let dong = |ky_boi, chuc_vu, co_quan, ngay, ly_do| DongHien { ky_boi, chuc_vu, co_quan, ngay, ly_do, email: false, thu_tu: DongHien::THU_TU_MAC_DINH };
    let goc = MauDau {
        ten: MAU_DAU_MAC_DINH.into(),
        hien_thi: SignatureMode::ImageAndText,
        co_mm: DAU_CO_MAC_DINH_MM,
        anh: None,
        dau_o: None,
        bo_cuc: ImageLayout::Left,
        ty_le_anh: None,
        khoang: None,
        dong: DongHien::default(),
        ly_do: String::new(),
        font: ap::DEFAULT_FONT_FAMILY.into(),
        co_chu: ap::DEFAULT_FONT_SIZE_PT,
        chu_dam: false,
        chu_nghieng: false,
        kieu_doan: KieuDoan::default(),
    };
    vec![
        goc.clone(),
        MauDau { ten: "Ký ban hành (dấu cơ quan)".into(), dong: dong(false, false, true, true, false), chu_dam: true, ..goc.clone() },
        MauDau { ten: "Ký nháy".into(), hien_thi: SignatureMode::Text, co_mm: (50.0, 12.0), co_chu: 7.0, chu_nghieng: true, ..goc.clone() },
        MauDau { ten: "Sao y bản chính".into(), dong: dong(true, false, true, true, true), ly_do: "Sao y bản chính".into(), ..goc.clone() },
        MauDau { ten: "Chỉ thông tin".into(), hien_thi: SignatureMode::Text, co_mm: (70.0, 20.0), dong: dong(true, true, true, true, false), font: "Arial".into(), co_chu: 8.0, ..goc },
    ]
}

impl MauDau {
    /// Mẫu tên `ten` chụp từ thiết kế đang có trong `c` với cỡ khung `co_mm`.
    pub fn tu_cau_hinh(ten: &str, c: &CauHinhKySo, co_mm: (f64, f64)) -> Self {
        Self {
            ten: ten.to_owned(),
            hien_thi: c.hien_thi,
            co_mm,
            anh: Some((c.anh.trim().to_owned(), c.anh2.trim().to_owned())),
            dau_o: c.dau_o,
            bo_cuc: c.bo_cuc,
            ty_le_anh: c.ty_le_anh,
            khoang: c.khoang,
            dong: c.dong,
            ly_do: c.ly_do.trim().to_owned(),
            font: c.font.clone(),
            co_chu: c.co_chu,
            chu_dam: c.chu_dam,
            chu_nghieng: c.chu_nghieng,
            kieu_doan: c.kieu_doan,
        }
    }

    /// Đưa thiết kế của mẫu vào `c` và ghi nhận đây là mẫu đang chọn. Cỡ khung nằm ở [`Self::co_mm`], nơi gọi áp
    /// cho bộ dấu đang dùng.
    pub fn ap(&self, c: &mut CauHinhKySo) {
        c.hien_thi = self.hien_thi;
        if let Some((a, b)) = &self.anh {
            (c.anh, c.anh2) = (a.clone(), b.clone());
        }
        (c.dau_o, c.bo_cuc, c.ty_le_anh, c.khoang) = (self.dau_o, self.bo_cuc, self.ty_le_anh, self.khoang);
        (c.dong, c.ly_do, c.font, c.co_chu) = (self.dong, self.ly_do.clone(), self.font.clone(), self.co_chu);
        (c.chu_dam, c.chu_nghieng, c.kieu_doan) = (self.chu_dam, self.chu_nghieng, self.kieu_doan);
        c.dau_co_mm = self.co_mm;
        c.mau_dau_chon = self.ten.clone();
    }

    /// Thiết kế trong `c` (cỡ khung `co_mm`) còn đúng như mẫu này. Không so "Hiển thị"; mẫu không kèm ảnh thì không
    /// so ảnh.
    pub fn khop(&self, c: &CauHinhKySo, co_mm: (f64, f64)) -> bool {
        let gan = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let cung_o = match (self.dau_o, c.dau_o) {
            (None, None) => true,
            (Some(a), Some(b)) => dau_o_ra_chu(a) == dau_o_ra_chu(b),
            _ => false,
        };
        gan(self.co_mm.0, co_mm.0)
            && gan(self.co_mm.1, co_mm.1)
            && self.anh.as_ref().is_none_or(|(a, b)| a.trim() == c.anh.trim() && b.trim() == c.anh2.trim())
            && cung_o
            && (self.bo_cuc, self.ty_le_anh, self.khoang, self.dong) == (c.bo_cuc, c.ty_le_anh, c.khoang, c.dong)
            && self.ly_do.trim() == c.ly_do.trim()
            && self.font == c.font
            && gan(self.co_chu, c.co_chu)
            && (self.chu_dam, self.chu_nghieng, self.kieu_doan) == (c.chu_dam, c.chu_nghieng, c.kieu_doan)
    }

    /// Mẫu do ứng dụng đặt sẵn (theo tên).
    pub fn la_san(&self) -> bool {
        mau_dau_san().iter().any(|m| m.ten == self.ten)
    }
}

/// Cấu hình Ký số (mọi khoá `ky_so.*`).
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhKySo {
    pub hien_thi: SignatureMode,
    pub ly_do: String,
    pub noi_ky: String,
    /// Đường dẫn ảnh chữ ký / dấu; rỗng = không có.
    pub anh: String,
    /// Ảnh thứ hai trong dấu (chỉ hiện ở bố cục tự do); rỗng = không có.
    pub anh2: String,
    /// Số lần xoay 90° theo chiều kim đồng hồ (0–3) của ảnh thứ nhất và ảnh thứ hai.
    pub anh_xoay: u8,
    pub anh2_xoay: u8,
    /// Lật gương trái–phải ảnh thứ nhất / thứ hai, áp trước khi xoay. Lật trên–dưới là lật này cộng xoay 180°.
    pub anh_lat: bool,
    pub anh2_lat: bool,
    /// Bố cục tự do của dấu; `None` = xếp theo `bo_cuc`.
    pub dau_o: Option<BoCucTuDo>,
    /// Cỡ khung dấu khi thêm dấu mới (mm).
    pub dau_co_mm: (f64, f64),
    /// Các dòng thông tin hiện trong dấu.
    pub dong: DongHien,
    /// Định dạng và múi giờ của dòng "Ngày ký".
    pub dinh_dang_ngay: DinhDangNgay,
    pub mui_gio: MuiGio,
    /// Không in tiêu đề "Ký bởi: ", "Ngày ký: "…, mỗi dòng chỉ còn thông tin.
    pub an_tieu_de: bool,
    /// In hoa chữ trong dấu (kiểu chung của cả cụm, như `chu_dam`); đoạn đặt riêng theo [`KieuDoan`].
    pub in_hoa: bool,
    pub bo_cuc: ImageLayout,
    /// Phần khối dành cho ảnh (%), `None` = tự động.
    pub ty_le_anh: Option<u8>,
    /// Khoảng cách ảnh – chữ (% khối), `None` = tự động.
    pub khoang: Option<u8>,
    pub font: String,
    pub co_chu: f64,
    /// Chữ thông tin trong dấu in đậm.
    pub chu_dam: bool,
    /// Chữ nghiêng (dùng bản nghiêng của phông nếu máy có).
    pub chu_nghieng: bool,
    /// Kiểu chữ riêng của từng đoạn (tiêu đề / thông tin của mỗi dòng); đoạn không đặt riêng theo `chu_dam`, `chu_nghieng`.
    pub kieu_doan: KieuDoan,
    /// Các mẫu dấu (đặt sẵn và tự lưu).
    pub mau_dau: Vec<MauDau>,
    /// Tên mẫu dấu đang chọn; rỗng = thiết kế chưa thuộc mẫu nào.
    pub mau_dau_chon: String,
    pub mau_chu: String,
    /// Độ đậm ảnh 40–250.
    pub anh_dam: i32,
    /// Độ dày nét chữ ký tay 0–200.
    pub anh_net: i32,
    /// Màu mực chữ ký tay; `None` giữ màu ảnh.
    pub anh_muc: Option<String>,
    pub kieu: SignKind,
    pub mau: Vec<SignatureProfile>,
    pub ra: OutputMode,
    /// Thư mục đích của kiểu ghi ra [`OutputMode::Folder`]; trống = chưa chọn.
    pub thu_muc_dich: String,
    pub tsa: String,
    pub song_song: usize,
    /// Trạng thái ô "Nhớ mã PIN" (mặc định bật: PIN nhập lần đầu được lưu vào kho mật khẩu của hệ điều hành, lần
    /// sau không hỏi lại cho tới khi PIN đổi); PIN không bao giờ vào cấu hình.
    pub nho_pin: bool,
    /// (macOS) đường dẫn module PKCS#11 thêm, ngăn bằng `;`.
    pub pkcs11_them: String,
    /// Mặc định khi mở thư mục: đặt dấu ở trang đầu (không thì trang cuối).
    pub dau_trang: TrangMacDinh,
    /// Mặc định khi mở thư mục: góc đặt dấu; `None` = Tự do.
    pub dau_goc: Option<Anchor>,
    /// Mặc định khi mở thư mục: mỗi file một dấu riêng (không thì một mẫu cho tất cả).
    pub dau_rieng: bool,
    /// Chỉ hiện chứng thư do CA Việt Nam cấp; chứng thư khác gom vào "Chứng thư khác (n)".
    pub chi_ca_viet_nam: bool,
}

impl Default for CauHinhKySo {
    fn default() -> Self {
        Self {
            hien_thi: SignatureMode::Text,
            ly_do: String::new(),
            noi_ky: String::new(),
            anh: String::new(),
            anh2: String::new(),
            anh_xoay: 0,
            anh2_xoay: 0,
            anh_lat: false,
            anh2_lat: false,
            dau_o: None,
            dau_co_mm: DAU_CO_MAC_DINH_MM,
            dong: DongHien::default(),
            dinh_dang_ngay: DinhDangNgay::default(),
            mui_gio: MuiGio::default(),
            an_tieu_de: false,
            in_hoa: false,
            bo_cuc: ImageLayout::Left,
            ty_le_anh: None,
            khoang: None,
            font: ap::DEFAULT_FONT_FAMILY.into(),
            co_chu: ap::DEFAULT_FONT_SIZE_PT,
            chu_dam: false,
            chu_nghieng: false,
            kieu_doan: KieuDoan::default(),
            mau_dau: mau_dau_san(),
            mau_dau_chon: MAU_DAU_MAC_DINH.into(),
            mau_chu: ap::DEFAULT_TEXT_COLOR.into(),
            anh_dam: si::DARKNESS_DEFAULT,
            anh_net: si::STROKE_DEFAULT,
            anh_muc: None,
            kieu: SignKind::Main,
            mau: default_profiles(),
            ra: OutputMode::default(),
            thu_muc_dich: String::new(),
            tsa: TSA_MAC_DINH.into(),
            song_song: song_song_mac_dinh(),
            nho_pin: true,
            dau_trang: TrangMacDinh::TuChon,
            dau_goc: None,
            dau_rieng: true,
            chi_ca_viet_nam: true,
            pkcs11_them: String::new(),
        }
    }
}

fn bo_dieu_khien(s: &str, toi_da: usize) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(toi_da).collect()
}

/// URL TSA hợp lệ: `http(s)://` + máy chủ, không khoảng trắng / ký tự điều khiển.
pub fn tsa_hop_le(url: &str) -> bool {
    let t = url.trim();
    let sau = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://"));
    t.len() <= TSA_TOI_DA
        && sau.is_some_and(|s| !s.is_empty() && !s.starts_with('/'))
        && !t.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Hướng của một ảnh trong dấu: lật gương trái–phải (`lat`) rồi xoay `xoay` lần 90° theo chiều kim đồng hồ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HuongAnh {
    pub xoay: u8,
    pub lat: bool,
}

impl HuongAnh {
    /// Xoay thêm 90° theo chiều kim đồng hồ.
    pub fn xoay_phai(self) -> Self {
        Self { xoay: (self.xoay + 1) % 4, ..self }
    }

    /// Lật gương trái–phải ảnh đang thấy (lật sau khi đã xoay tương đương lật trước rồi xoay ngược lại).
    pub fn lat_ngang(self) -> Self {
        Self { xoay: (4 - self.xoay % 4) % 4, lat: !self.lat }
    }

    /// Lật trên–dưới ảnh đang thấy: lật trái–phải rồi xoay 180°.
    pub fn lat_doc(self) -> Self {
        let h = self.lat_ngang();
        Self { xoay: (h.xoay + 2) % 4, ..h }
    }

    /// Áp hướng này lên ảnh đã giải mã.
    pub fn ap(self, anh: image::DynamicImage) -> image::DynamicImage {
        let anh = if self.lat { anh.fliph() } else { anh };
        match self.xoay % 4 {
            1 => anh.rotate90(),
            2 => anh.rotate180(),
            3 => anh.rotate270(),
            _ => anh,
        }
    }
}

impl CauHinhKySo {
    /// Hướng của ảnh thứ nhất (`thu_hai` = false) hoặc ảnh thứ hai.
    pub fn huong_anh(&self, thu_hai: bool) -> HuongAnh {
        if thu_hai { HuongAnh { xoay: self.anh2_xoay, lat: self.anh2_lat } } else { HuongAnh { xoay: self.anh_xoay, lat: self.anh_lat } }
    }

    pub fn dat_huong_anh(&mut self, thu_hai: bool, h: HuongAnh) {
        if thu_hai { (self.anh2_xoay, self.anh2_lat) = (h.xoay % 4, h.lat) } else { (self.anh_xoay, self.anh_lat) = (h.xoay % 4, h.lat) }
    }

    /// Đưa mọi giá trị về khoảng hợp lệ; giá trị hỏng về mặc định.
    pub fn lam_sach(&mut self) {
        self.thu_muc_dich = bo_dieu_khien(&self.thu_muc_dich, 1000).trim().to_owned();
        if self.ra == OutputMode::Folder && self.thu_muc_dich.is_empty() {
            self.ra = OutputMode::Beside;
        }
        let md = Self::default();
        self.ly_do = bo_dieu_khien(&self.ly_do, LY_DO_TOI_DA);
        self.noi_ky = bo_dieu_khien(&self.noi_ky, LY_DO_TOI_DA);
        self.anh = bo_dieu_khien(&self.anh, 1000);
        self.anh2 = bo_dieu_khien(&self.anh2, 1000);
        if self.anh.trim().is_empty() {
            self.anh = std::mem::take(&mut self.anh2);
            self.anh_xoay = std::mem::take(&mut self.anh2_xoay);
            self.anh_lat = std::mem::take(&mut self.anh2_lat);
        }
        (self.anh_xoay, self.anh2_xoay) = (self.anh_xoay % 4, self.anh2_xoay % 4);
        let co = |v: f64, md: f64| if v.is_finite() { v.clamp(DAU_CO_KHOANG_MM.0, DAU_CO_KHOANG_MM.1) } else { md };
        self.dau_co_mm = (co(self.dau_co_mm.0, md.dau_co_mm.0), co(self.dau_co_mm.1, md.dau_co_mm.1));
        self.dau_o = self.dau_o.and_then(|o| {
            Some(BoCucTuDo { anh: o.anh.clean()?, anh2: o.anh2.clean()?, chu: o.chu.clean()?, chu_giua: o.chu_giua })
        });
        self.pkcs11_them = bo_dieu_khien(&self.pkcs11_them, 2000);
        self.ty_le_anh = self.ty_le_anh.map(|v| v.clamp(IMAGE_SHARE_MIN, IMAGE_SHARE_MAX));
        self.khoang = self.khoang.map(|v| v.min(IMAGE_GAP_MAX));
        if !ap::FONT_FAMILIES.contains(&self.font.as_str()) {
            self.font = md.font;
        }
        self.co_chu = if self.co_chu.is_finite() {
            self.co_chu.clamp(ap::MIN_FONT_SIZE_PT, ap::MAX_FONT_SIZE_PT)
        } else {
            md.co_chu
        };
        if !is_hex_color(&self.mau_chu) {
            self.mau_chu = md.mau_chu;
        }
        self.anh_dam = self.anh_dam.clamp(si::DARKNESS_MIN, si::DARKNESS_MAX);
        self.anh_net = self.anh_net.clamp(si::STROKE_MIN, si::STROKE_MAX);
        if self.anh_muc.as_deref().is_some_and(|c| !is_hex_color(c)) {
            self.anh_muc = None;
        }
        self.tsa = self.tsa.trim().to_owned();
        if !tsa_hop_le(&self.tsa) {
            self.tsa = md.tsa;
        }
        self.song_song = self.song_song.clamp(SONG_SONG_KHOANG.0, SONG_SONG_KHOANG.1);
        lam_sach_mau(&mut self.mau);
        // Mẫu dấu: tên gọn, không trùng, số lượng có hạn; không còn mẫu nào thì về bộ đặt sẵn
        let mut ten_da_co: Vec<String> = Vec::new();
        self.mau_dau.retain_mut(|m| {
            m.ten = bo_dieu_khien(&m.ten, TEN_MAU_TOI_DA);
            m.ly_do = bo_dieu_khien(&m.ly_do, LY_DO_TOI_DA);
            let giu = !m.ten.is_empty() && !ten_da_co.contains(&m.ten) && ten_da_co.len() < MAU_DAU_TOI_DA;
            if giu {
                ten_da_co.push(m.ten.clone());
            }
            giu
        });
        if self.mau_dau.is_empty() {
            self.mau_dau = mau_dau_san();
        }
        if !self.mau_dau.iter().any(|m| m.ten == self.mau_dau_chon) {
            self.mau_dau_chon.clear();
        }
    }

    /// Mẫu dấu đang chọn.
    pub fn mau_dau_dang_chon(&self) -> Option<&MauDau> {
        self.mau_dau.iter().find(|m| m.ten == self.mau_dau_chon)
    }

    /// Các mẫu đặt sẵn đã bị xoá khỏi danh sách (để lấy lại).
    pub fn mau_dau_san_thieu(&self) -> Vec<MauDau> {
        mau_dau_san().into_iter().filter(|m| !self.mau_dau.iter().any(|x| x.ten == m.ten)).collect()
    }

    /// Bản chỉ giữ các trường sửa ở trang Cấu hình (còn lại mặc định): so hai bản này để biết trang có thay đổi chưa lưu.
    pub fn chi_phan_cau_hinh(&self) -> Self {
        let md = Self::default();
        Self {
            tsa: self.tsa.clone(),
            font: self.font.clone(),
            ly_do: self.ly_do.clone(),
            noi_ky: self.noi_ky.clone(),
            song_song: self.song_song,
            pkcs11_them: self.pkcs11_them.clone(),
            ra: self.ra,
            hien_thi: self.hien_thi,
            co_chu: self.co_chu,
            nho_pin: self.nho_pin,
            dau_trang: self.dau_trang,
            dau_goc: self.dau_goc,
            dau_rieng: self.dau_rieng,
            chi_ca_viet_nam: self.chi_ca_viet_nam,
            ..md
        }
    }

    /// Lấy các trường của trang Cấu hình từ `tu`, giữ nguyên phần còn lại (do màn Ký số tự ghi: mẫu, ảnh…).
    pub fn ap_phan_cau_hinh(&mut self, tu: &Self) {
        let p = tu.chi_phan_cau_hinh();
        (self.tsa, self.font, self.ly_do, self.noi_ky, self.song_song, self.pkcs11_them) =
            (p.tsa, p.font, p.ly_do, p.noi_ky, p.song_song, p.pkcs11_them);
        (self.ra, self.hien_thi, self.co_chu, self.nho_pin) = (p.ra, p.hien_thi, p.co_chu, p.nho_pin);
        (self.dau_trang, self.dau_goc, self.dau_rieng, self.chi_ca_viet_nam) = (p.dau_trang, p.dau_goc, p.dau_rieng, p.chi_ca_viet_nam);
        self.lam_sach();
    }

    /// Đưa các trường của trang Cấu hình về mặc định, giữ phần còn lại.
    pub fn mac_dinh_phan_cau_hinh(&mut self) {
        let md = Self::default();
        self.ap_phan_cau_hinh(&md);
    }

    /// Kiểu hiển thị thực dùng: kiểu có ảnh mà chưa chọn ảnh thì chỉ hiện chữ.
    pub fn hien_thi_hieu_luc(&self) -> SignatureMode {
        match self.hien_thi {
            SignatureMode::Image | SignatureMode::ImageAndText if self.anh.trim().is_empty() => SignatureMode::Text,
            m => m,
        }
    }

    /// Ô của từng phần đang hiện trong dấu. Xếp theo `bo_cuc` thì phần duy nhất đang hiện phủ kín khung; bố cục tự
    /// do thì mỗi phần giữ ô đã kéo thả.
    pub fn o_dau(&self) -> ODau {
        let che_do = self.hien_thi_hieu_luc();
        let co_anh = matches!(che_do, SignatureMode::ImageAndText | SignatureMode::Image);
        let co_chu = matches!(che_do, SignatureMode::ImageAndText | SignatureMode::Text);
        if let Some(o) = self.dau_o {
            return ODau {
                anh: co_anh.then_some(o.anh),
                anh2: (co_anh && !self.anh2.trim().is_empty()).then_some(o.anh2),
                chu: co_chu.then_some(o.chu),
                chu_giua: o.chu_giua,
            };
        }
        let kin = PartBox { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        if !(co_anh && co_chu) {
            return ODau { anh: co_anh.then_some(kin), anh2: None, chu: co_chu.then_some(kin), chu_giua: false };
        }
        let doc = self.bo_cuc.is_stacked();
        let phan = self.ty_le_anh.map_or(if doc { 0.55 } else { DAU_THAT_MM / DAU_CO_MAC_DINH_MM.0 }, |v| f64::from(v.clamp(IMAGE_SHARE_MIN, IMAGE_SHARE_MAX)) / 100.0);
        let ho = self.khoang.map_or(0.03, |v| f64::from(v.min(IMAGE_GAP_MAX)) / 100.0);
        let con = (1.0 - phan - ho).max(0.05);
        // (đầu, dài) của ảnh và của chữ theo chiều xếp
        let (a, c) = match self.bo_cuc {
            ImageLayout::Left | ImageLayout::Top => ((0.0, phan), (1.0 - con, con)),
            ImageLayout::Right | ImageLayout::Bottom => ((1.0 - phan, phan), (0.0, con)),
        };
        let o = |(dau, dai): (f64, f64)| if doc { PartBox { x: 0.0, y: dau, w: 1.0, h: dai } } else { PartBox { x: dau, y: 0.0, w: dai, h: 1.0 } };
        ODau { anh: Some(o(a)), anh2: None, chu: Some(o(c)), chu_giua: doc }
    }

    /// Các dòng chữ của dấu theo những dòng đang bật; dòng không có nội dung thì bỏ, không còn dòng nào thì giữ
    /// "Ký bởi".
    pub fn dong_thong_tin(&self, ten: &str, chuc_vu: &str, co_quan: &str, email: &str, gio: &str) -> Vec<String> {
        self.doan_thong_tin(ten, chuc_vu, co_quan, email, gio).into_iter().map(|(_, nhan, gia_tri)| nhan + &gia_tri).collect()
    }

    /// Như [`Self::dong_thong_tin`] nhưng mỗi dòng tách hai đoạn: `(thứ tự dòng trong [`KieuDoan`], tiêu đề kèm
    /// ": ", thông tin)`; bật [`Self::an_tieu_de`] thì tiêu đề rỗng.
    pub fn doan_thong_tin(&self, ten: &str, chuc_vu: &str, co_quan: &str, email: &str, gio: &str) -> Vec<(usize, String, String)> {
        let d = self.dong;
        // Giá trị theo chỉ số của `TRUONG`; in theo `d.thu_tu`
        let gia_tri = [ten, chuc_vu, co_quan, gio, self.ly_do.as_str(), email];
        let doan = |i: usize, v: &str| (i, self.chu_in(i, 0, &self.tieu_de(TRUONG[i].1)), self.chu_in(i, 1, v.trim()));
        let dong: Vec<(usize, String, String)> =
            d.thu_tu.iter().map(|&i| i as usize).filter(|&i| d.bat(i) && !gia_tri[i].trim().is_empty()).map(|i| doan(i, gia_tri[i])).collect();
        if dong.is_empty() { vec![doan(0, ten)] } else { dong }
    }

    /// Chữ của đoạn `phan` ở dòng `dong`: in hoa khi đoạn đó đặt kiểu in hoa.
    pub fn chu_in(&self, dong: usize, phan: usize, s: &str) -> String {
        if self.kieu_cua(dong, phan).hoa { s.to_uppercase() } else { s.to_owned() }
    }

    /// Tiêu đề của một dòng thông tin kèm ": ", hoặc rỗng khi ẩn tiêu đề.
    pub fn tieu_de(&self, nhan: &str) -> String {
        if self.an_tieu_de { String::new() } else { format!("{nhan}: ") }
    }

    /// Kiểu chữ của đoạn `phan` (0 = tiêu đề, 1 = thông tin) ở dòng `dong`: kiểu riêng nếu có, không thì kiểu chung.
    pub fn kieu_cua(&self, dong: usize, phan: usize) -> KieuChu {
        self.kieu_doan.0.get(dong).and_then(|d| d.get(phan).copied().flatten()).unwrap_or(KieuChu { dam: self.chu_dam, nghieng: self.chu_nghieng, hoa: self.in_hoa })
    }

    /// Mẫu cho trang có khổ `paper`.
    pub fn mau_cho(&self, paper: Option<Paper>, landscape: bool) -> SignatureProfile {
        pick_profile(&self.mau, paper, landscape)
    }

    /// Đường dẫn module PKCS#11 người dùng thêm (dùng cho `nguon_voi_them` trên macOS).
    pub fn pkcs11_them_duong_dan(&self) -> Vec<PathBuf> {
        self.pkcs11_them
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    /// Áp một khoá (bỏ tiền tố `ky_so.`). Khoá lạ, giá trị sai: bỏ qua. Gọi [`Self::lam_sach`] sau khi áp xong.
    pub fn doc_khoa(&mut self, khoa: &str, v: &str) {
        let so = || v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite());
        let bool_ = || match v {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        match khoa {
            "hien_thi" => self.hien_thi = SignatureMode::tu_khoa(v).unwrap_or(self.hien_thi),
            "ly_do" => self.ly_do = v.to_owned(),
            "noi_ky" => self.noi_ky = v.to_owned(),
            "anh" => self.anh = v.to_owned(),
            "anh2" => self.anh2 = v.to_owned(),
            "anh_xoay" => self.anh_xoay = so().map_or(self.anh_xoay, |x| (x as i64).rem_euclid(4) as u8),
            "anh_lat" => self.anh_lat = v.trim() == "1",
            "anh2_lat" => self.anh2_lat = v.trim() == "1",
            "anh2_xoay" => self.anh2_xoay = so().map_or(self.anh2_xoay, |x| (x as i64).rem_euclid(4) as u8),
            "dau_o" => self.dau_o = dau_o_tu_chu(v).or(self.dau_o),
            "dau_co" => {
                if let Some((w, h)) = v.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?))) {
                    self.dau_co_mm = (w, h);
                }
            }
            "dong" => self.dong = DongHien::tu_khoa(v).unwrap_or(self.dong),
            "dinh_dang_ngay" => self.dinh_dang_ngay = DinhDangNgay::tu_khoa(v).unwrap_or(self.dinh_dang_ngay),
            "mui_gio" => self.mui_gio = MuiGio::tu_khoa(v).unwrap_or(self.mui_gio),
            "an_tieu_de" => self.an_tieu_de = v.trim() == "1",
            "in_hoa" => self.in_hoa = v.trim() == "1",
            "bo_cuc" => self.bo_cuc = bo_cuc_tu_ten(v).unwrap_or(self.bo_cuc),
            "ty_le_anh" => self.ty_le_anh = so().map(|x| x as u8).or(self.ty_le_anh),
            "khoang" => self.khoang = so().map(|x| x as u8).or(self.khoang),
            "font" => self.font = v.to_owned(),
            "co_chu" => self.co_chu = so().unwrap_or(self.co_chu),
            "chu_dam" => self.chu_dam = bool_().unwrap_or(self.chu_dam),
            "chu_nghieng" => self.chu_nghieng = bool_().unwrap_or(self.chu_nghieng),
            "kieu_doan" => self.kieu_doan = KieuDoan::tu_khoa(v).unwrap_or(self.kieu_doan),
            "mau_dau" => {
                if let Some(ds) = mau_dau_tu_json(v) {
                    self.mau_dau = ds;
                }
            }
            "mau_dau_chon" => self.mau_dau_chon = v.to_owned(),
            "mau_chu" => self.mau_chu = v.to_owned(),
            "anh_dam" => self.anh_dam = so().map_or(self.anh_dam, |x| x as i32),
            "anh_net" => self.anh_net = so().map_or(self.anh_net, |x| x as i32),
            "anh_muc" => self.anh_muc = (!v.is_empty()).then(|| v.to_owned()),
            "kieu" => {
                self.kieu = match v {
                    "chinh" => SignKind::Main,
                    "nhay" => SignKind::Initial,
                    _ => self.kieu,
                }
            }
            "mau" => self.mau = mau_tu_json(v),
            "ra" => {
                self.ra = match v {
                    // Chỉ còn là kiểu thư mục khi có thư mục đích (xem `lam_sach`)
                    "thu_muc" => OutputMode::Folder,
                    "canh_file" => OutputMode::Beside,
                    "ghi_de" => OutputMode::Overwrite,
                    _ => self.ra,
                }
            }
            "thu_muc_dich" => self.thu_muc_dich = v.to_owned(),
            "tsa" => self.tsa = v.to_owned(),
            "song_song" => self.song_song = so().map_or(self.song_song, |x| x.max(0.0) as usize),
            "nho_pin" => self.nho_pin = bool_().unwrap_or(self.nho_pin),
            // Khoá của bản trước: chỉ có "trang đầu" (1) hoặc không
            "dau_trang_dau" => {
                if bool_() == Some(true) {
                    self.dau_trang = TrangMacDinh::Dau;
                }
            }
            "dau_trang" => {
                self.dau_trang = match v {
                    "tu_chon" => TrangMacDinh::TuChon,
                    "cuoi" => TrangMacDinh::Cuoi,
                    "dau" => TrangMacDinh::Dau,
                    _ => self.dau_trang,
                }
            }
            "dau_rieng" => self.dau_rieng = bool_().unwrap_or(self.dau_rieng),
            "chi_ca_viet_nam" => self.chi_ca_viet_nam = bool_().unwrap_or(self.chi_ca_viet_nam),
            "dau_goc" => {
                self.dau_goc = match v {
                    "tren_trai" => Some(Anchor::Tl),
                    "tren_phai" => Some(Anchor::Tr),
                    "duoi_trai" => Some(Anchor::Bl),
                    "duoi_phai" => Some(Anchor::Br),
                    "tu_do" => None,
                    _ => self.dau_goc,
                }
            }
            "pkcs11_them" => self.pkcs11_them = v.to_owned(),
            _ => {}
        }
    }

    /// Các dòng `ky_so.<khoá>=<giá trị>\n` của giá trị khác mặc định (đã làm sạch, không chứa xuống dòng).
    pub fn ghi_khoa(&self) -> String {
        let mut c = self.clone();
        c.lam_sach();
        let md = Self::default();
        let mut s = String::new();
        let mut them = |khoa: &str, gia_tri: String, khac: bool| {
            if khac {
                s += &format!("{TIEN_TO}{khoa}={gia_tri}\n");
            }
        };
        them("hien_thi", c.hien_thi.khoa().into(), c.hien_thi != md.hien_thi);
        them("ly_do", c.ly_do.clone(), c.ly_do != md.ly_do);
        them("noi_ky", c.noi_ky.clone(), c.noi_ky != md.noi_ky);
        them("anh", c.anh.clone(), c.anh != md.anh);
        them("anh2", c.anh2.clone(), c.anh2 != md.anh2);
        them("anh_xoay", c.anh_xoay.to_string(), c.anh_xoay != md.anh_xoay);
        them("anh2_xoay", c.anh2_xoay.to_string(), c.anh2_xoay != md.anh2_xoay);
        them("anh_lat", "1".into(), c.anh_lat);
        them("anh2_lat", "1".into(), c.anh2_lat);
        if let Some(o) = c.dau_o {
            them("dau_o", dau_o_ra_chu(o), true);
        }
        them("dau_co", format!("{}x{}", c.dau_co_mm.0, c.dau_co_mm.1), c.dau_co_mm != md.dau_co_mm);
        them("dong", c.dong.khoa(), c.dong != md.dong);
        them("dinh_dang_ngay", c.dinh_dang_ngay.khoa().into(), c.dinh_dang_ngay != md.dinh_dang_ngay);
        them("mui_gio", c.mui_gio.khoa().into(), c.mui_gio != md.mui_gio);
        them("an_tieu_de", if c.an_tieu_de { "1" } else { "0" }.into(), c.an_tieu_de != md.an_tieu_de);
        them("in_hoa", "1".into(), c.in_hoa);
        them("bo_cuc", bo_cuc_ten(c.bo_cuc).into(), c.bo_cuc != md.bo_cuc);
        them("ty_le_anh", c.ty_le_anh.unwrap_or(0).to_string(), c.ty_le_anh.is_some());
        them("khoang", c.khoang.unwrap_or(0).to_string(), c.khoang.is_some());
        them("font", c.font.clone(), c.font != md.font);
        them("co_chu", c.co_chu.to_string(), c.co_chu != md.co_chu);
        them("chu_dam", "1".into(), c.chu_dam);
        them("chu_nghieng", "1".into(), c.chu_nghieng);
        them("kieu_doan", c.kieu_doan.khoa(), c.kieu_doan != md.kieu_doan);
        them("mau_dau", mau_dau_ra_json(&c.mau_dau), c.mau_dau != md.mau_dau);
        // Giá trị rỗng (thiết kế chưa thuộc mẫu nào) cũng phải ghi, vì mặc định là mẫu đầu
        them("mau_dau_chon", c.mau_dau_chon.clone(), c.mau_dau_chon != md.mau_dau_chon);
        them("mau_chu", c.mau_chu.clone(), c.mau_chu != md.mau_chu);
        them("anh_dam", c.anh_dam.to_string(), c.anh_dam != md.anh_dam);
        them("anh_net", c.anh_net.to_string(), c.anh_net != md.anh_net);
        them("anh_muc", c.anh_muc.clone().unwrap_or_default(), c.anh_muc.is_some());
        them("kieu", if c.kieu == SignKind::Main { "chinh" } else { "nhay" }.into(), c.kieu != md.kieu);
        them("mau", mau_ra_json(&c.mau), c.mau != md.mau);
        them("ra", c.ra.khoa().into(), c.ra != md.ra);
        them("thu_muc_dich", c.thu_muc_dich.clone(), !c.thu_muc_dich.is_empty());
        them("tsa", c.tsa.clone(), c.tsa != md.tsa);
        them("song_song", c.song_song.to_string(), c.song_song != md.song_song);
        them("nho_pin", "0".into(), !c.nho_pin);
        them("dau_trang", if c.dau_trang == TrangMacDinh::Dau { "dau" } else { "cuoi" }.into(), c.dau_trang != md.dau_trang);
        them("dau_rieng", "0".into(), !c.dau_rieng);
        them("chi_ca_viet_nam", "0".into(), !c.chi_ca_viet_nam);
        let goc = match c.dau_goc {
            Some(Anchor::Tl) => "tren_trai",
            Some(Anchor::Tr) => "tren_phai",
            Some(Anchor::Bl) => "duoi_trai",
            Some(Anchor::Br) => "duoi_phai",
            _ => "tu_do",
        };
        them("dau_goc", goc.into(), c.dau_goc.is_some());
        them("pkcs11_them", c.pkcs11_them.clone(), c.pkcs11_them != md.pkcs11_them);
        s
    }
}

/// Mẫu → một dòng JSON gọn.
fn mau_dau_ra_json(ds: &[MauDau]) -> String {
    let ds: Vec<Value> = ds
        .iter()
        .map(|m| {
            json!({
                "ten": m.ten,
                "hien_thi": m.hien_thi.khoa(),
                "rong": m.co_mm.0,
                "cao": m.co_mm.1,
                "anh": m.anh.as_ref().map(|(a, b)| json!([a, b])),
                "dau_o": m.dau_o.map(dau_o_ra_chu),
                "bo_cuc": bo_cuc_ten(m.bo_cuc),
                "ty_le_anh": m.ty_le_anh,
                "khoang": m.khoang,
                "dong": m.dong.khoa(),
                "ly_do": m.ly_do,
                "font": m.font,
                "co_chu": m.co_chu,
                "dam": m.chu_dam,
                "nghieng": m.chu_nghieng,
                "kieu_doan": m.kieu_doan.khoa(),
            })
        })
        .collect();
    Value::Array(ds).to_string()
}

/// Đọc danh sách mẫu dấu; JSON hỏng thì `None` (giữ danh sách đang có). Trường thiếu / sai lấy theo mẫu mặc định.
fn mau_dau_tu_json(text: &str) -> Option<Vec<MauDau>> {
    let Ok(Value::Array(ds)) = serde_json::from_str::<Value>(text) else { return None };
    let md = mau_dau_san().swap_remove(0);
    let chu = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let so = |o: &Value, k: &str, mac_dinh: f64| o.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(mac_dinh);
    let phan_tram = |o: &Value, k: &str| o.get(k).and_then(Value::as_u64).map(|x| x.min(100) as u8);
    let co = |v: f64, mac_dinh: f64| if (DAU_CO_KHOANG_MM.0..=DAU_CO_KHOANG_MM.1).contains(&v) { v } else { mac_dinh };
    Some(
        ds.iter()
            .filter(|o| o.is_object())
            .map(|o| MauDau {
                ten: chu(o, "ten").unwrap_or_default(),
                hien_thi: chu(o, "hien_thi").and_then(|v| SignatureMode::tu_khoa(&v)).unwrap_or(md.hien_thi),
                co_mm: (co(so(o, "rong", md.co_mm.0), md.co_mm.0), co(so(o, "cao", md.co_mm.1), md.co_mm.1)),
                anh: o.get("anh").and_then(Value::as_array).map(|a| {
                    let lay = |i: usize| a.get(i).and_then(Value::as_str).map(|x| bo_dieu_khien(x, 1000)).unwrap_or_default();
                    (lay(0), lay(1))
                }),
                dau_o: chu(o, "dau_o").and_then(|v| dau_o_tu_chu(&v)),
                bo_cuc: chu(o, "bo_cuc").and_then(|v| bo_cuc_tu_ten(&v)).unwrap_or(md.bo_cuc),
                ty_le_anh: phan_tram(o, "ty_le_anh"),
                khoang: phan_tram(o, "khoang"),
                dong: chu(o, "dong").and_then(|v| DongHien::tu_khoa(&v)).unwrap_or(md.dong),
                ly_do: chu(o, "ly_do").unwrap_or_default(),
                font: chu(o, "font").filter(|f| ap::FONT_FAMILIES.contains(&f.as_str())).unwrap_or_else(|| md.font.clone()),
                co_chu: so(o, "co_chu", md.co_chu).clamp(ap::MIN_FONT_SIZE_PT, ap::MAX_FONT_SIZE_PT),
                chu_dam: o.get("dam").and_then(Value::as_bool).unwrap_or(false),
                chu_nghieng: o.get("nghieng").and_then(Value::as_bool).unwrap_or(false),
                kieu_doan: chu(o, "kieu_doan").and_then(|v| KieuDoan::tu_khoa(&v)).unwrap_or_default(),
            })
            .collect(),
    )
}

fn mau_ra_json(mau: &[SignatureProfile]) -> String {
    let ds: Vec<Value> = mau
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "ten": p.name,
                "mac_dinh": p.is_default,
                "kho": ten_kho(p.paper),
                "huong": if p.orientation == Orientation::Landscape { "ngang" } else { "dung" },
                "trang": match p.page { PagePick::First => "dau", PagePick::Last => "cuoi", PagePick::All => "tat_ca" },
                "neo": neo_ten(p.anchor),
                "le_x": p.margin_mm.x,
                "le_y": p.margin_mm.y,
                "ti_le": p.scale,
            })
        })
        .collect();
    Value::Array(ds).to_string()
}

/// JSON → mẫu; JSON hỏng hoặc không có mẫu nào hợp lệ thì mẫu mặc định (không panic).
fn mau_tu_json(text: &str) -> Vec<SignatureProfile> {
    let Ok(Value::Array(ds)) = serde_json::from_str::<Value>(text) else { return default_profiles() };
    let md = SignatureProfile::default();
    let chu = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let so = |o: &Value, k: &str, mac_dinh: f64| o.get(k).and_then(Value::as_f64).unwrap_or(mac_dinh);
    let mau: Vec<SignatureProfile> = ds
        .iter()
        .filter(|o| o.is_object())
        .map(|o| SignatureProfile {
            id: chu(o, "id").unwrap_or_default(),
            name: chu(o, "ten").unwrap_or_default(),
            is_default: o.get("mac_dinh").and_then(Value::as_bool).unwrap_or(false),
            paper: chu(o, "kho").and_then(|v| kho_tu_ten(&v)).unwrap_or(md.paper),
            orientation: if chu(o, "huong").as_deref() == Some("ngang") { Orientation::Landscape } else { Orientation::Portrait },
            page: match chu(o, "trang").as_deref() {
                Some("dau") => PagePick::First,
                Some("tat_ca") => PagePick::All,
                _ => PagePick::Last,
            },
            anchor: chu(o, "neo").and_then(|v| neo_tu_ten(&v)).unwrap_or(md.anchor),
            margin_mm: MarginMm { x: so(o, "le_x", md.margin_mm.x), y: so(o, "le_y", md.margin_mm.y) },
            scale: so(o, "ti_le", f64::from(md.scale)).clamp(0.0, 1e6) as u32,
        })
        .collect();
    if mau.is_empty() { default_profiles() } else { mau }
}

fn lam_sach_mau(mau: &mut Vec<SignatureProfile>) {
    mau.truncate(MAX_MAU);
    if mau.is_empty() {
        *mau = default_profiles();
        return;
    }
    let mut da_co = std::collections::HashSet::new();
    for (i, p) in mau.iter_mut().enumerate() {
        p.name = bo_dieu_khien(&p.name, 60);
        if p.name.is_empty() {
            p.name = format!("Khổ {}", ten_kho(p.paper));
        }
        p.id = bo_dieu_khien(&p.id, 40);
        if p.id.is_empty() || !da_co.insert(p.id.clone()) {
            p.id = format!("mau-{}", i + 1);
            da_co.insert(p.id.clone());
        }
        p.scale = p.scale.clamp(SCALE_MIN, SCALE_MAX);
        let sua = |v: f64, toi_da: f64| if v.is_finite() { v.clamp(0.0, toi_da) } else { 3.0 };
        p.margin_mm.x = sua(p.margin_mm.x, MARGIN_X_MAX_MM);
        p.margin_mm.y = sua(p.margin_mm.y, MARGIN_Y_MAX_MM);
    }
    let so_mac_dinh = mau.iter().filter(|p| p.is_default).count();
    if so_mac_dinh != 1 {
        let dau = mau.iter().position(|p| p.is_default).unwrap_or(0);
        for (i, p) in mau.iter_mut().enumerate() {
            p.is_default = i == dau;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(noi_dung: &str) -> CauHinhKySo {
        let mut c = CauHinhKySo::default();
        for dong in noi_dung.lines() {
            if let Some((k, v)) = dong.split_once('=') {
                if let Some(khoa) = k.trim().strip_prefix(TIEN_TO) {
                    c.doc_khoa(khoa, v.trim());
                }
            }
        }
        c.lam_sach();
        c
    }

    #[test]
    fn mac_dinh_khong_ghi_khoa_nao() {
        assert_eq!(CauHinhKySo::default().ghi_khoa(), "");
        assert_eq!(CauHinhKySo::default().tsa, "http://tsa.ca.gov.vn/");
        assert!(CauHinhKySo::default().ly_do.is_empty());
    }

    #[test]
    fn ghi_roi_doc_lai_bang_nhau() {
        let c = CauHinhKySo {
            hien_thi: SignatureMode::ImageAndText,
            ly_do: "Phê duyệt".into(),
            noi_ky: "Hà Nội".into(),
            anh: "/tmp/chu ky=1.png".into(),
            anh2: "/tmp/dau.png".into(),
            anh_xoay: 1,
            anh2_xoay: 3,
            anh_lat: true,
            anh2_lat: false,
            dau_o: Some(BoCucTuDo { anh: PartBox { x: 0.0, y: 0.0, w: 0.25, h: 1.0 }, anh2: PartBox { x: 0.5, y: 0.125, w: 0.5, h: 0.75 }, chu: PartBox { x: 0.25, y: 0.0, w: 0.75, h: 0.5 }, chu_giua: true }),
            dau_co_mm: (70.0, 42.5),
            dong: DongHien { ky_boi: true, chuc_vu: true, co_quan: false, ngay: false, ly_do: true, email: false, thu_tu: [4, 3, 5, 2, 1, 0] },
            dinh_dang_ngay: DinhDangNgay::NgayGio,
            mui_gio: MuiGio::GmtNgoac,
            an_tieu_de: true,
            in_hoa: true,
            bo_cuc: ImageLayout::Bottom,
            ty_le_anh: Some(40),
            khoang: Some(5),
            font: "Arial".into(),
            co_chu: 11.5,
            chu_dam: true,
            chu_nghieng: true,
            kieu_doan: {
                let mut k = KieuDoan::default();
                k.0[0][1] = Some(KieuChu { dam: true, nghieng: false, hoa: true });
                k.0[3][0] = Some(KieuChu { dam: false, nghieng: false, hoa: false });
                k
            },
            mau_dau: {
                let mut ds = mau_dau_san();
                ds.push(MauDau { ten: "Mẫu thử".into(), anh: Some(("/tmp/dau.png".into(), String::new())), co_mm: (70.0, 42.5), chu_nghieng: true, ..ds[0].clone() });
                ds
            },
            mau_dau_chon: "Mẫu thử".into(),
            mau_chu: "#112233".into(),
            anh_dam: 180,
            anh_net: 60,
            anh_muc: Some("#0a0a0a".into()),
            kieu: SignKind::Initial,
            mau: vec![SignatureProfile { id: "x".into(), name: "Mẫu riêng".into(), scale: 80, anchor: Anchor::Tl, page: PagePick::All, ..SignatureProfile::default() }],
            ra: OutputMode::Folder,
            thu_muc_dich: "/tmp/ket qua".into(),
            tsa: "https://tsa.example.vn/ts".into(),
            song_song: if song_song_mac_dinh() == 3 { 4 } else { 3 },
            nho_pin: false,
            pkcs11_them: "/opt/a.dylib;/opt/b.dylib".into(),
            dau_trang: TrangMacDinh::Dau,
            dau_goc: Some(Anchor::Tl),
            dau_rieng: false,
            chi_ca_viet_nam: false,
        };
        let ghi = c.ghi_khoa();
        assert!(ghi.lines().all(|d| d.starts_with("ky_so.")));
        assert_eq!(doc(&ghi), c);
    }

    #[test]
    fn json_mau_chua_dau_bang_va_van_doc_duoc_qua_dong_khoa_gia_tri() {
        let c = CauHinhKySo { mau: vec![SignatureProfile { name: "a=b;c".into(), ..SignatureProfile::default() }], ..Default::default() };
        let ghi = c.ghi_khoa();
        assert_eq!(ghi.lines().count(), 1, "một dòng duy nhất");
        assert_eq!(doc(&ghi).mau[0].name, "a=b;c");
    }

    #[test]
    fn json_mau_hong_ve_mac_dinh_khong_panic() {
        for hong in ["", "khong phai json", "{}", "[1,2]", "[]", "[{\"kho\":\"Z9\"}", "null"] {
            let c = doc(&format!("ky_so.mau={hong}\n"));
            assert!(!c.mau.is_empty(), "{hong}");
        }
        assert_eq!(doc("ky_so.mau=khong phai json").mau, default_profiles());
        // Phần tử thiếu trường: lấy mặc định của mẫu A4.
        let c = doc(r#"ky_so.mau=[{"id":"m1"}]"#);
        assert_eq!((c.mau.len(), c.mau[0].paper, c.mau[0].scale), (1, Paper::A4, 100));
    }

    #[test]
    fn url_tsa_sai_ve_mac_dinh() {
        for sai in ["ftp://tsa.vn", "tsa.ca.gov.vn", "http://", "https:///x", "http://a b", "javascript:alert(1)", ""] {
            assert_eq!(doc(&format!("ky_so.tsa={sai}\n")).tsa, TSA_MAC_DINH, "{sai}");
        }
        assert_eq!(doc("ky_so.tsa=https://tsa.example.vn/x\n").tsa, "https://tsa.example.vn/x");
        assert_eq!(doc("ky_so.tsa=  http://tsa.example.vn  \n").tsa, "http://tsa.example.vn");
    }

    #[test]
    fn gia_tri_ngoai_khoang_duoc_ep_va_gia_tri_la_bi_bo() {
        let c = doc(
            "ky_so.co_chu=99\nky_so.mau_chu=do\nky_so.font=Comic Sans\nky_so.anh_dam=5\nky_so.anh_net=900\n\
             ky_so.anh_muc=#12\nky_so.ty_le_anh=3\nky_so.khoang=99\nky_so.song_song=100\nky_so.hien_thi=la\n\
             ky_so.kieu=la\nky_so.ra=la\nky_so.bo_cuc=la\nky_so.nho_pin=2\n",
        );
        let md = CauHinhKySo::default();
        assert_eq!(c.co_chu, ap::MAX_FONT_SIZE_PT);
        assert_eq!((c.mau_chu.as_str(), c.font.as_str()), (ap::DEFAULT_TEXT_COLOR, ap::DEFAULT_FONT_FAMILY));
        assert_eq!((c.anh_dam, c.anh_net, c.anh_muc), (si::DARKNESS_MIN, si::STROKE_MAX, None));
        assert_eq!((c.ty_le_anh, c.khoang), (Some(IMAGE_SHARE_MIN), Some(IMAGE_GAP_MAX)));
        assert_eq!(c.song_song, SONG_SONG_KHOANG.1);
        assert_eq!((c.hien_thi, c.kieu, c.ra, c.bo_cuc, c.nho_pin), (md.hien_thi, md.kieu, md.ra, md.bo_cuc, true));
        assert_eq!(doc("ky_so.song_song=0\n").song_song, SONG_SONG_KHOANG.0);
    }

    #[test]
    fn khoa_la_va_file_cu_khong_co_ky_so_cho_mac_dinh() {
        assert_eq!(doc("ky_so.xyz=1\nhe_so_a0=20\n"), CauHinhKySo::default());
        assert_eq!(doc(""), CauHinhKySo::default());
    }

    #[test]
    fn ly_do_bo_xuong_dong_va_cat_do_dai() {
        let c = CauHinhKySo { ly_do: format!("  a\nb\r\tc{}", "x".repeat(300)), ..Default::default() };
        let ghi = c.ghi_khoa();
        assert_eq!(ghi.lines().count(), 1);
        let d = doc(&ghi);
        assert!(d.ly_do.starts_with("abc") && d.ly_do.chars().count() == LY_DO_TOI_DA);
    }

    #[test]
    fn mau_nhieu_mac_dinh_giu_mau_dau_va_id_trung_duoc_doi() {
        let m = |id: &str, d: bool| SignatureProfile { id: id.into(), is_default: d, ..Default::default() };
        let c = CauHinhKySo { mau: vec![m("x", true), m("x", true), SignatureProfile { scale: 1000, margin_mm: MarginMm { x: -4.0, y: 500.0 }, ..m("", false) }], ..Default::default() };
        let d = doc(&c.ghi_khoa());
        assert_eq!(d.mau.iter().filter(|p| p.is_default).count(), 1);
        assert!(d.mau[0].is_default);
        let ids: std::collections::HashSet<_> = d.mau.iter().map(|p| p.id.clone()).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(d.mau[2].scale, SCALE_MAX);
        assert_eq!((d.mau[2].margin_mm.x, d.mau[2].margin_mm.y), (0.0, MARGIN_Y_MAX_MM));
    }

    #[test]
    fn mau_mac_dinh_theo_khung_dau_tien() {
        let p = default_profiles();
        let a4 = &p[0];
        assert!(a4.is_default && a4.paper == Paper::A4);
        assert_eq!((a4.anchor, a4.page, a4.margin_mm, a4.scale), (Anchor::Br, PagePick::Last, MarginMm { x: 15.0, y: 20.0 }, 100));
        let dong: Vec<_> = p.iter().map(|x| (x.paper, x.orientation, x.margin_mm.x, x.margin_mm.y, x.scale)).collect();
        assert_eq!(
            dong,
            [
                (Paper::A4, Orientation::Portrait, 15.0, 20.0, 100),
                (Paper::A5, Orientation::Portrait, 10.0, 12.0, 70),
                (Paper::A3, Orientation::Landscape, 20.0, 20.0, 130),
                (Paper::A2, Orientation::Landscape, 25.0, 25.0, 160),
                (Paper::A1, Orientation::Landscape, 30.0, 30.0, 200),
            ]
        );
    }

    #[test]
    fn chon_mau_theo_kho_va_huong() {
        let c = CauHinhKySo::default();
        assert_eq!(c.mau_cho(Some(Paper::A3), true).id, "a3");
        assert_eq!(c.mau_cho(Some(Paper::A3), false).id, "a3", "khớp khổ khi không có mẫu đúng hướng");
        assert_eq!(c.mau_cho(Some(Paper::A5), false).id, "a5");
        assert_eq!(c.mau_cho(None, false).id, "a4", "khổ lạ thì dùng mẫu mặc định");
    }

    #[test]
    fn kieu_co_anh_ma_chua_chon_anh_chi_hien_chu() {
        let mut c = CauHinhKySo { hien_thi: SignatureMode::Image, ..Default::default() };
        assert_eq!(c.hien_thi_hieu_luc(), SignatureMode::Text);
        c.anh = "/a.png".into();
        assert_eq!(c.hien_thi_hieu_luc(), SignatureMode::Image);
        c.hien_thi = SignatureMode::Hidden;
        assert_eq!(c.hien_thi_hieu_luc(), SignatureMode::Hidden);
    }

    #[test]
    fn o_cua_tung_phan_theo_kieu_hien_thi_va_bo_cuc() {
        let kin = PartBox { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        // Chỉ chữ (chưa có ảnh): chữ phủ kín khung
        let mut c = CauHinhKySo::default();
        assert_eq!(c.o_dau(), ODau { anh: None, anh2: None, chu: Some(kin), chu_giua: false });
        // Ảnh + chữ xếp ngang: ảnh bên trái, chữ bên phải, không chồng nhau
        c.anh = "/a.png".into();
        c.hien_thi = SignatureMode::ImageAndText;
        let o = c.o_dau();
        let (a, ch) = (o.anh.unwrap(), o.chu.unwrap());
        assert!(a.x == 0.0 && a.x + a.w < ch.x && (ch.x + ch.w - 1.0).abs() < 1e-9 && a.h == 1.0 && !o.chu_giua, "{o:?}");
        // Xếp dọc: ảnh ở trên, chữ ở dưới và căn giữa
        c.bo_cuc = ImageLayout::Top;
        let o = c.o_dau();
        let (a, ch) = (o.anh.unwrap(), o.chu.unwrap());
        assert!(a.y == 0.0 && a.y + a.h < ch.y && (ch.y + ch.h - 1.0).abs() < 1e-9 && o.chu_giua, "{o:?}");
        // Chỉ dấu: ảnh phủ kín; Ẩn hết: không có phần nào
        c.hien_thi = SignatureMode::Image;
        assert_eq!(c.o_dau(), ODau { anh: Some(kin), anh2: None, chu: None, chu_giua: false });
        c.hien_thi = SignatureMode::Hidden;
        assert_eq!(c.o_dau(), ODau::default());
        // Tự do: mỗi phần giữ ô của nó; ảnh thứ hai chỉ hiện khi đã chọn file
        c.hien_thi = SignatureMode::ImageAndText;
        c.dau_o = Some(BoCucTuDo::CHONG);
        assert_eq!(c.o_dau(), ODau { anh: Some(kin), anh2: None, chu: Some(kin), chu_giua: true });
        c.anh2 = "/b.png".into();
        assert_eq!(c.o_dau().anh2, Some(BoCucTuDo::CHONG.anh2));
        c.hien_thi = SignatureMode::Text;
        assert_eq!(c.o_dau(), ODau { anh: None, anh2: None, chu: Some(kin), chu_giua: true });
    }

    #[test]
    fn dong_thong_tin_theo_cac_dong_dang_bat() {
        let mut c = CauHinhKySo::default();
        // Mặc định như mẫu: Người ký, Chức vụ, Email, Cơ quan, Thời gian ký (có tiêu đề)
        assert_eq!(
            c.dong_thong_tin("An", "Chủ tịch", "UBND", "an@x.vn", "01/12/2026 10:00"),
            ["Người ký: An", "Chức vụ: Chủ tịch", "Email: an@x.vn", "Cơ quan: UBND", "Thời gian ký: 01/12/2026 10:00"]
        );
        c.dong = DongHien { ky_boi: true, chuc_vu: true, co_quan: true, ngay: false, ly_do: true, email: false, thu_tu: DongHien::THU_TU_MAC_DINH };
        c.ly_do = "Phê duyệt".into();
        assert_eq!(c.dong_thong_tin("An", "Chủ tịch", "UBND", "e", "x"), ["Người ký: An", "Chức vụ: Chủ tịch", "Cơ quan: UBND", "Lý do: Phê duyệt"]);
        // Đổi thứ tự: Cơ quan lên đầu
        c.dong.di_chuyen(3, 0);
        assert_eq!(c.dong.thu_tu[0], 2);
        assert_eq!(c.dong_thong_tin("An", "Chủ tịch", "UBND", "e", "x")[0], "Cơ quan: UBND");
        // Chứng thư không ghi chức vụ / cơ quan, lý do trống: bỏ các dòng đó
        c.ly_do.clear();
        assert_eq!(c.dong_thong_tin("An", "", " ", "", "x"), ["Người ký: An"]);
        // Không còn dòng nào có nội dung: vẫn giữ "Người ký"
        c.dong = DongHien { ky_boi: false, chuc_vu: true, co_quan: false, ngay: false, ly_do: false, email: false, thu_tu: DongHien::THU_TU_MAC_DINH };
        assert_eq!(c.dong_thong_tin("An", "", "", "", "x"), ["Người ký: An"]);
    }

    #[test]
    fn dong_hien_doc_ban_cu_va_luu_thu_tu() {
        // Bản cũ chỉ liệt kê các dòng bật: giữ thứ tự in, các trường còn lại tắt
        let d = DongHien::tu_khoa("ky_boi,ngay").unwrap();
        assert!(d.ky_boi && d.ngay && !d.email && !d.chuc_vu);
        assert_eq!(&d.thu_tu[..2], &[0, 3]);
        let mut moi = DongHien::default();
        moi.di_chuyen(5, 1);
        assert_eq!(DongHien::tu_khoa(&moi.khoa()), Some(moi));
        assert_eq!(DongHien::default().khoa(), "ky_boi,chuc_vu,email,co_quan,ngay,!ly_do");
        // Kiểu đoạn bản cũ (5 trường) vẫn đọc được
        assert!(KieuDoan::tu_khoa("tt--tttttt").is_some());
    }

    #[test]
    fn gia_tri_thiet_ke_dau_hong_thi_ve_mac_dinh() {
        let c = doc("ky_so.dau_o=1,2,3;x\nky_so.dau_co=5x9000\nky_so.dong=\nky_so.anh2=/b.png\n");
        assert_eq!(c.dau_o, None);
        assert_eq!(c.dau_co_mm, (DAU_CO_KHOANG_MM.0, DAU_CO_KHOANG_MM.1));
        assert_eq!(c.dong, DongHien::default());
        assert_eq!((c.anh.as_str(), c.anh2.as_str()), ("/b.png", ""), "chỉ có ảnh thứ hai thì đưa lên làm ảnh đầu");
    }

    #[test]
    fn module_pkcs11_them_tach_theo_dau_cham_phay() {
        let c = CauHinhKySo { pkcs11_them: " /a/x.dylib ; ;/b/y.dylib;".into(), ..Default::default() };
        assert_eq!(c.pkcs11_them_duong_dan(), [PathBuf::from("/a/x.dylib"), PathBuf::from("/b/y.dylib")]);
        assert!(CauHinhKySo::default().pkcs11_them_duong_dan().is_empty());
    }

    #[test]
    fn phan_cau_hinh_chi_dong_vao_truong_cua_trang() {
        let man = CauHinhKySo { nho_pin: true, ly_do: "cũ".into(), tsa: "http://cu.vn".into(), kieu: SignKind::Initial, anh: "/a.png".into(), ..Default::default() };
        let trang = CauHinhKySo { ly_do: "mới".into(), tsa: "khong-hop-le".into(), font: "Arial".into(), song_song: 2, pkcs11_them: "/x.dylib".into(), nho_pin: false, kieu: SignKind::Main, ..Default::default() };
        let mut ket = man.clone();
        ket.ap_phan_cau_hinh(&trang);
        assert_eq!((ket.ly_do.as_str(), ket.font.as_str(), ket.song_song, ket.pkcs11_them.as_str()), ("mới", "Arial", 2, "/x.dylib"));
        assert_eq!(ket.tsa, TSA_MAC_DINH, "URL sai được làm sạch khi áp");
        assert!(ket.kieu == SignKind::Initial && ket.anh == "/a.png", "phần do màn Ký số ghi được giữ");
        assert!(!ket.nho_pin, "Nhớ mã PIN thuộc trang Cấu hình");
        ket.mac_dinh_phan_cau_hinh();
        assert_eq!((ket.ly_do.as_str(), ket.font.as_str()), ("", ap::DEFAULT_FONT_FAMILY));
        assert!(man.chi_phan_cau_hinh().nho_pin);
        assert_eq!(man.chi_phan_cau_hinh().anh, "");
    }

    #[test]
    fn mac_dinh_dat_dau_va_ghi_ra_doc_ghi_duoc_file_cu_thu_muc_thanh_canh_goc() {
        let c = CauHinhKySo { dau_trang: TrangMacDinh::Dau, dau_goc: Some(Anchor::Bl), dau_rieng: false, ra: OutputMode::Overwrite, ..Default::default() };
        let khoa = c.ghi_khoa();
        for can in ["ky_so.dau_trang=dau", "ky_so.dau_goc=duoi_trai", "ky_so.dau_rieng=0", "ky_so.ra=ghi_de"] {
            assert!(khoa.contains(can), "{can} trong {khoa}");
        }
        let mut d = CauHinhKySo::default();
        for dong in khoa.lines() {
            let (k, v) = dong.split_once('=').unwrap();
            d.doc_khoa(k.trim_start_matches("ky_so."), v);
        }
        assert_eq!((d.dau_trang, d.dau_goc, d.dau_rieng, d.ra), (TrangMacDinh::Dau, Some(Anchor::Bl), false, OutputMode::Overwrite));
        // Khoá của bản trước vẫn đọc được
        assert_eq!(doc("ky_so.dau_trang_dau=1\nky_so.dau_rieng=1\n").dau_trang, TrangMacDinh::Dau);
        let md = CauHinhKySo::default();
        assert_eq!((md.dau_trang, md.dau_goc, md.dau_rieng), (TrangMacDinh::TuChon, None, true), "mặc định: Tự chọn, Tự do, Riêng từng file");
        // File cấu hình cũ ghi thư mục _DaKySo: đọc thành cạnh file gốc
        d.doc_khoa("ra", "thu_muc");
        d.lam_sach();
        assert_eq!(d.ra, OutputMode::Beside);
        // Có thư mục đích thì là kiểu ghi ra thư mục
        d.doc_khoa("thu_muc_dich", "/tmp/ket-qua");
        d.doc_khoa("ra", "thu_muc");
        d.lam_sach();
        assert_eq!((d.ra, d.thu_muc_dich.as_str()), (OutputMode::Folder, "/tmp/ket-qua"));
    }

    #[test]
    fn cau_hinh_khong_chua_pin() {
        let c = CauHinhKySo { nho_pin: false, ..Default::default() };
        assert_eq!(c.ghi_khoa(), "ky_so.nho_pin=0\n");
    }

    #[test]
    fn chu_ngay_ky_theo_dinh_dang_va_mui_gio() {
        // 1_795_057_200 = 19/11/2026 10:00:00 giờ Việt Nam
        let t = |d, m| chu_ngay_ky(1_795_057_200, 45, d, m);
        assert_eq!(t(DinhDangNgay::NgayGioGiay, MuiGio::GmtNgoac), "19/11/2026 10:00:00 (GMT+7)");
        assert_eq!(t(DinhDangNgay::NgayGio, MuiGio::Khong), "19/11/2026 10:00");
        assert_eq!(t(DinhDangNgay::NgayGioMiligiay, MuiGio::Gmt), "19/11/2026 10:00:00.045 GMT+7");
        assert_eq!(t(DinhDangNgay::IsoMiligiay, MuiGio::Lech), "2026-11-19T10:00:00.045+07:00");
        assert_eq!(t(DinhDangNgay::MyNgayGio, MuiGio::UtcNgoac), "11/19/2026 10:00:00 (UTC+07:00)");
        assert_eq!(t(DinhDangNgay::ChamNgayGio, MuiGio::Lech), "2026.11.19 10:00:00 +07:00");
        assert_eq!(t(DinhDangNgay::IsoNgay, MuiGio::GmtNgoac), "2026-11-19", "chỉ có ngày thì không ghi múi giờ");
        let md = CauHinhKySo::default();
        assert_eq!(chu_ngay_ky(1_795_057_200, 123, md.dinh_dang_ngay, md.mui_gio), "19.11.2026 10:00:00 +07:00", "mặc định như mẫu");
        let c = CauHinhKySo { dinh_dang_ngay: DinhDangNgay::NgayGio, mui_gio: MuiGio::GmtNgoac, ..Default::default() };
        let d = doc(&c.ghi_khoa());
        assert_eq!((d.dinh_dang_ngay, d.mui_gio), (DinhDangNgay::NgayGio, MuiGio::GmtNgoac));
        let an = CauHinhKySo { an_tieu_de: true, ..Default::default() };
        assert_eq!(an.dong_thong_tin("An", "", "", "", "01/12/2026"), ["An", "01/12/2026"], "ẩn tiêu đề: chỉ còn thông tin");
        let hien = CauHinhKySo { an_tieu_de: false, in_hoa: true, ..Default::default() };
        assert_eq!(hien.dong_thong_tin("Ủy ban phường", "", "", "", "01/12/2026"), ["NGƯỜI KÝ: ỦY BAN PHƯỜNG", "THỜI GIAN KÝ: 01/12/2026"]);
        // In hoa riêng một đoạn: chỉ đoạn thông tin người ký
        let mut rieng = CauHinhKySo { an_tieu_de: false, ..Default::default() };
        rieng.kieu_doan.0[0][1] = Some(KieuChu { hoa: true, ..Default::default() });
        assert_eq!(rieng.dong_thong_tin("Ủy ban phường", "", "", "", "x"), ["Người ký: ỦY BAN PHƯỜNG", "Thời gian ký: x"]);
        assert_eq!(KieuDoan::tu_khoa(&rieng.kieu_doan.khoa()), Some(rieng.kieu_doan));
        let d = doc(&an.ghi_khoa());
        assert!(d.an_tieu_de);
        assert!(doc(&hien.ghi_khoa()).in_hoa);
    }
}
