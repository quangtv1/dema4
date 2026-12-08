//! Chủ đề giao diện chung: bảng màu, họ font, cài font và kiểu egui cho cả app.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, epaint::text::VariationCoords, Color32, CornerRadius, FontData, FontTweak, RichText, Stroke, TextStyle};

use crate::chung::cau_hinh::{CauHinhGiaoDien, CO_CHU_MAC_DINH, DS_PHONG, THU_PHONG_TOI_DA, THU_PHONG_TOI_THIEU};

// Bảng màu xám kiểu Windows cổ điển; chỉ nút Đếm/Dừng và chữ cảnh báo có màu
pub(crate) const NEN: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
pub(crate) const VIEN: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
pub(crate) const VIEN_NHAT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
pub(crate) const NUT: Color32 = Color32::from_rgb(0xE1, 0xE1, 0xE1);
pub(crate) const NUT_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF1, 0xFB);
pub(crate) const CHU: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub(crate) const CHU_PHU: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
pub(crate) const XANH_LA: Color32 = Color32::from_rgb(0x00, 0x80, 0x00);
pub(crate) const DO: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
pub(crate) const CHU_MO: Color32 = Color32::from_rgb(0xA8, 0xA8, 0xA8);
/// Màu phần đã chạy của thanh tiến độ (xanh nhạt cho dễ nhìn)
pub(crate) const XAM_TIEN_DO: Color32 = Color32::from_rgb(0xA8, 0xD1, 0xF5);
pub(crate) const XANH_COBALT: Color32 = Color32::from_rgb(0x00, 0x47, 0xAB);

pub(crate) const NEN_TIEU_DE: Color32 = Color32::from_rgb(0xEB, 0xEB, 0xEB);
pub(crate) const NEN_TAB: Color32 = Color32::from_rgb(0xF7, 0xF7, 0xF7);
pub(crate) const NEN_TAB_CHON: Color32 = Color32::from_rgb(0xDC, 0xEB, 0xFA);
pub(crate) const VIEN_TAB_CHON: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);
pub(crate) const NEN_XEN_KE: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);

/// Màu nhấn của một chức năng ở Trang chủ và màn đầu: `net` cho nét / viền, `dam` cho nét icon bản đậm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MauNhan {
    pub net: Color32,
    pub dam: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl MauNhan {
    const fn moi(net: u32, dam: u32) -> Self {
        MauNhan { net: rgb(net), dam: rgb(dam) }
    }

    /// Nền ô icon: màu nhấn ~16 % (alpha 0x29).
    pub fn nen_16(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.net.r(), self.net.g(), self.net.b(), 0x29)
    }
}

pub(crate) const NHAN_KY_SO: MauNhan = MauNhan::moi(0xbe123c, 0x9f1239);

// Token chữ / viền / nền của Trang chủ và màn đầu (prototype đã duyệt)
pub(crate) const MD_CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
pub(crate) const MD_CHU_PHU: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
pub(crate) const MD_VIEN: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe3);
pub(crate) const MD_XANH: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);
pub(crate) const MD_LINK: Color32 = Color32::from_rgb(0x1f, 0x5f, 0xbf);

pub(crate) use crate::chung::cau_hinh::MauGiaoDien;

/// Phông chữ chọn được ở Cấu hình › Giao diện.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Phong {
    #[default]
    RedHatText,
    Consolas,
    GoogleSansFlex,
    SegoeUi,
    Roboto,
    Arial,
}

impl Phong {
    pub const TAT_CA: [Phong; 6] = [Phong::RedHatText, Phong::Consolas, Phong::GoogleSansFlex, Phong::SegoeUi, Phong::Roboto, Phong::Arial];

    /// Tên lưu ở cấu hình và hiện ở ô thả (khớp `DS_PHONG`).
    pub fn ten(self) -> &'static str {
        DS_PHONG[self as usize]
    }

    pub fn tu_ten(ten: &str) -> Option<Phong> {
        Self::TAT_CA.into_iter().find(|p| p.ten().eq_ignore_ascii_case(ten))
    }

    /// Phông mặc định của mẫu: Red Hat Console → Red Hat Text, Cổ điển → Google Sans Flex.
    pub fn mac_dinh(mau: MauGiaoDien) -> Phong {
        match mau {
            MauGiaoDien::RedHat => Phong::RedHatText,
            MauGiaoDien::CoDien => Phong::GoogleSansFlex,
        }
    }
}

/// Chủ đề đang áp cho cả app. App đặt lại mỗi khung hình từ cấu hình (`dat`); nơi vẽ đọc bằng `hien_tai`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChuDe {
    pub mau: MauGiaoDien,
    /// Phông đã chọn (cấu hình rỗng → mặc định của mẫu).
    pub phong: Phong,
    /// Cỡ chữ cơ sở 12 / 14 / 16 / 18 px.
    pub co: u8,
    /// Chỉ số màu nhấn 0..6 (xem `nhan`).
    pub mau_nhan: u8,
    /// Mỗi chức năng một màu (tắt → xám, xem `rh::mau_cn`).
    pub mau_chuc_nang: bool,
    /// Bo góc tấm (px) ở Red Hat Console.
    pub bo_tam: u8,
    /// Mật độ Gọn.
    pub gon: bool,
    pub hieu_ung: bool,
    /// Thu phóng giao diện (%).
    pub thu_phong: u16,
}

impl Default for ChuDe {
    fn default() -> Self {
        Self::tu_cau_hinh(&CauHinhGiaoDien::default())
    }
}

impl ChuDe {
    pub fn tu_cau_hinh(c: &CauHinhGiaoDien) -> Self {
        ChuDe {
            mau: c.mau,
            phong: Phong::tu_ten(&c.phong).unwrap_or_else(|| Phong::mac_dinh(c.mau)),
            co: c.co_chu,
            mau_nhan: c.mau_nhan,
            mau_chuc_nang: c.mau_chuc_nang,
            bo_tam: c.bo_tam,
            gon: c.gon,
            hieu_ung: c.hieu_ung,
            thu_phong: c.thu_phong,
        }
    }

    /// Hệ số cỡ chữ so với cỡ chuẩn 14 px.
    pub fn he_so_co(&self) -> f32 {
        f32::from(self.co) / f32::from(CO_CHU_MAC_DINH)
    }
}

fn id_chu_de() -> egui::Id {
    egui::Id::NULL.with("chu_de_giao_dien")
}

/// Chủ đề đã áp thật (phông, kiểu, thu phóng) — so với chủ đề mới để chỉ làm lại phần đổi.
fn id_da_ap() -> egui::Id {
    egui::Id::NULL.with("chu_de_giao_dien_da_ap")
}

/// Hệ số cỡ chữ và bo góc tấm cho hình / chữ tự vẽ không có `ctx` (`rh::chu`, `rh::dam`, `rh::tam`…): mỗi lần `dat` ghi lại.
/// Chạy thật thì cả app dùng một bản; khi chạy test, mỗi test (một luồng) có bản riêng — các test mở nhiều app song song
/// với cỡ chữ / bo góc khác nhau, dùng chung một bản thì test này làm lệch kích thước giao diện của test kia.
#[cfg(not(test))]
mod toan_cuc {
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Bit của f32, 1.0 = cỡ 14.
    static HE_SO_CO: AtomicU32 = AtomicU32::new(0x3F80_0000);
    static BO_TAM: AtomicU32 = AtomicU32::new(16);

    pub fn he_so_co() -> f32 {
        f32::from_bits(HE_SO_CO.load(Ordering::Relaxed))
    }
    pub fn bo_tam() -> f32 {
        BO_TAM.load(Ordering::Relaxed) as f32
    }
    pub fn dat(he_so_co: f32, bo_tam: u8) {
        HE_SO_CO.store(he_so_co.to_bits(), Ordering::Relaxed);
        BO_TAM.store(u32::from(bo_tam), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod toan_cuc {
    use std::cell::Cell;

    thread_local! {
        static HE_SO_CO: Cell<f32> = const { Cell::new(1.0) };
        static BO_TAM: Cell<u8> = const { Cell::new(16) };
    }

    pub fn he_so_co() -> f32 {
        HE_SO_CO.with(Cell::get)
    }
    pub fn bo_tam() -> f32 {
        f32::from(BO_TAM.with(Cell::get))
    }
    pub fn dat(he_so_co: f32, bo_tam: u8) {
        HE_SO_CO.with(|c| c.set(he_so_co));
        BO_TAM.with(|c| c.set(bo_tam));
    }
}

/// Hệ số cỡ chữ đang áp (cỡ / 14); chữ tự vẽ nhân với số này.
pub(crate) fn he_so_co() -> f32 {
    toan_cuc::he_so_co()
}

/// Cỡ chữ `x` (px, viết theo cỡ Vừa 14) theo cỡ chữ đang chọn ở Cấu hình › Giao diện. Mọi cỡ chữ ghi tay đi qua đây.
pub(crate) fn co(x: f32) -> f32 {
    x * he_so_co()
}

/// Hệ số khung chứa chữ (nút, tab, dòng bảng, thanh): đổi theo cỡ chữ nhưng chậm hơn — nửa mức đổi của chữ
/// (Rất lớn: chữ ×1,29, khung ×1,14; Nhỏ: chữ ×0,86, khung ×0,93), để giao diện không phình quá khi chữ to.
pub(crate) fn he_so_khung() -> f32 {
    1.0 + (he_so_co() - 1.0) * 0.5
}

/// Kích thước khung chứa chữ `x` (px, theo cỡ Vừa) — chiều cao nút, tab, dòng, thanh; bề ngang cột chứa chữ.
pub(crate) fn khung(x: f32) -> f32 {
    x * he_so_khung()
}

/// Bo góc tấm của Red Hat Console đang chọn (Tròn 16 / Vừa 8 / Vuông 0), cho hình tự vẽ không có `ctx`.
pub(crate) fn bo_tam() -> f32 {
    toan_cuc::bo_tam()
}

/// Chủ đề đang dùng; chưa đặt thì là mặc định (Red Hat Console).
pub(crate) fn hien_tai(ctx: &egui::Context) -> ChuDe {
    ctx.data(|d| d.get_temp::<ChuDe>(id_chu_de())).unwrap_or_default()
}

/// Đặt chủ đề. Chỉ phần khác chủ đề đã áp mới làm lại: đổi phông → nạp lại phông (dựng lại atlas chữ), đổi cỡ chữ /
/// mật độ / hiệu ứng / màu nhấn → cập nhật kiểu, đổi thu phóng → `set_zoom_factor`. Gọi mỗi khung hình vẫn rẻ.
pub(crate) fn dat(ctx: &egui::Context, cd: ChuDe) {
    ctx.data_mut(|d| d.insert_temp(id_chu_de(), cd));
    let Some(cu) = ctx.data(|d| d.get_temp::<ChuDe>(id_da_ap())) else { return };
    if cu == cd {
        return;
    }
    if cu.phong != cd.phong {
        nap_phong(ctx, &cd);
    }
    if (cu.co, cu.gon, cu.hieu_ung, cu.mau_nhan, cu.mau) != (cd.co, cd.gon, cd.hieu_ung, cd.mau_nhan, cd.mau) {
        cap_nhat_kieu(ctx, &cd);
    }
    if cu.thu_phong != cd.thu_phong {
        ctx.set_zoom_factor(f32::from(cd.thu_phong) / 100.0);
    }
    toan_cuc::dat(cd.he_so_co(), cd.bo_tam);
    ctx.data_mut(|d| d.insert_temp(id_da_ap(), cd));
}

/// Người dùng vừa đổi thu phóng bằng phím (Ctrl +/−, Ctrl+0) → mức mới (%), để app ghi vào cấu hình; chưa đổi → `None`.
pub(crate) fn thu_phong_do_nguoi_dung(ctx: &egui::Context) -> Option<u16> {
    let da_ap = ctx.data(|d| d.get_temp::<ChuDe>(id_da_ap()))?;
    let phan_tram = (ctx.zoom_factor() * 100.0).round().clamp(f32::from(THU_PHONG_TOI_THIEU), f32::from(THU_PHONG_TOI_DA)) as u16;
    (phan_tram != da_ap.thu_phong).then_some(phan_tram)
}

pub(crate) fn la_co_dien(ctx: &egui::Context) -> bool {
    hien_tai(ctx).mau == MauGiaoDien::CoDien
}

/// Hiệu ứng khi rê chuột (nước dâng ở ô icon, chuyển động) đang bật.
pub(crate) fn co_hieu_ung(ctx: &egui::Context) -> bool {
    hien_tai(ctx).hieu_ung
}

/// Mật độ Gọn đang bật.
pub(crate) fn la_gon(ctx: &egui::Context) -> bool {
    hien_tai(ctx).gon
}

/// Màu nhấn đang chọn: `chinh` cho nút chính, liên kết, ô đang chọn; `dam` khi rê chuột / nhấn; `nhat` cho nền nhạt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SacThai {
    pub chinh: Color32,
    pub dam: Color32,
    pub nhat: Color32,
}

/// 6 màu nhấn theo thứ tự chọn ở Cấu hình: Xanh dương (mặc định), Đỏ Red Hat, Tím, Xanh lá, Xanh ngọc, Cam.
pub(crate) const MAU_NHAN: [(&str, SacThai); 6] = [
    ("Xanh dương", SacThai { chinh: rgb(0x0066cc), dam: rgb(0x004d99), nhat: rgb(0xe0f0ff) }),
    ("Đỏ Red Hat", SacThai { chinh: rgb(0xee0000), dam: rgb(0xa30000), nhat: rgb(0xfce3e3) }),
    ("Tím", SacThai { chinh: rgb(0x5e40be), dam: rgb(0x3d2785), nhat: rgb(0xece6ff) }),
    ("Xanh lá", SacThai { chinh: rgb(0x3e8635), dam: rgb(0x2b5e24), nhat: rgb(0xe9f7df) }),
    ("Xanh ngọc", SacThai { chinh: rgb(0x147878), dam: rgb(0x0d5454), nhat: rgb(0xdaf2f2) }),
    ("Cam", SacThai { chinh: rgb(0xca6c0f), dam: rgb(0x8f4c0a), nhat: rgb(0xffe8cc) }),
];

/// Màu nhấn của chủ đề đang dùng.
pub(crate) fn nhan(ctx: &egui::Context) -> SacThai {
    MAU_NHAN[usize::from(hien_tai(ctx).mau_nhan).min(MAU_NHAN.len() - 1)].1
}

/// Tên họ font đậm (egui không có chữ đậm sẵn, strong() chỉ đổi màu)
pub(crate) const HO_FONT_DAM: &str = "dam";
pub(crate) const HO_FONT_TRANG: &str = "trang";
pub(crate) const HO_FONT_TRANG_DAM: &str = "trang_dam";

/// In đậm thật bằng họ font đậm của hệ thống
pub(crate) trait ChuDam {
    fn dam(self) -> Self;
}

impl ChuDam for RichText {
    fn dam(self) -> Self {
        self.family(egui::FontFamily::Name(HO_FONT_DAM.into()))
    }
}

/// Thư mục phông của hệ thống (Windows, macOS); thư mục không có thì bỏ qua khi quét.
fn thu_muc_phong() -> Vec<PathBuf> {
    let mut ds: Vec<PathBuf> = vec![r"C:\Windows\Fonts".into(), "/Library/Fonts".into(), "/System/Library/Fonts".into(), "/System/Library/Fonts/Supplemental".into()];
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        ds.push(PathBuf::from(d).join(r"Microsoft\Windows\Fonts"));
    }
    if let Some(h) = std::env::var_os("HOME") {
        ds.push(PathBuf::from(h).join("Library/Fonts"));
    }
    ds
}

/// Tên tệp (viết thường) của một phông hệ thống: bản thường, bản đậm, và tiền tố tệp phông biến thiên (một tệp chứa cả
/// hai, đặt đậm bằng trục `wght`).
struct TepPhong {
    thuong: &'static [&'static str],
    dam: &'static [&'static str],
    bien_thien: &'static [&'static str],
}

fn tep_phong(p: Phong) -> Option<TepPhong> {
    Some(match p {
        // Red Hat Text và Google Sans Flex nhúng trong app
        Phong::RedHatText | Phong::GoogleSansFlex => return None,
        Phong::Consolas => TepPhong { thuong: &["consola.ttf"], dam: &["consolab.ttf"], bien_thien: &[] },
        Phong::SegoeUi => TepPhong { thuong: &["segoeui.ttf"], dam: &["segoeuisb.ttf", "segoeuib.ttf"], bien_thien: &[] },
        Phong::Roboto => TepPhong { thuong: &["roboto-regular.ttf", "roboto.ttf"], dam: &["roboto-bold.ttf"], bien_thien: &["roboto["] },
        Phong::Arial => TepPhong { thuong: &["arial.ttf"], dam: &["arialbd.ttf", "arial bold.ttf"], bien_thien: &[] },
    })
}

/// Phông đã đăng ký vào `FontDefinitions`: tên bản thường, tên bản đậm.
struct PhongDaDang {
    thuong: String,
    dam: String,
}

/// Tìm phông `p` ở thư mục phông hệ thống và đăng ký vào `fonts` (id `chon` / `chon_dam`); không có trên máy → `None`.
fn dang_ky_phong_he_thong(fonts: &mut egui::FontDefinitions, p: Phong) -> Option<PhongDaDang> {
    let tep = tep_phong(p)?;
    // Mục lục tệp ở các thư mục phông: (tên viết thường, đường dẫn)
    let muc_luc: Vec<(String, PathBuf)> = thu_muc_phong()
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|r| r.flatten())
        .filter_map(|e| Some((e.file_name().to_str()?.to_lowercase(), e.path())))
        .collect();
    let tim = |ds: &[&str]| ds.iter().find_map(|ten| muc_luc.iter().find(|(t, _)| t == ten).map(|(_, d)| d.clone()));
    let doc = |d: &PathBuf| std::fs::read(d).ok();
    let blob = |b: Vec<u8>| Arc::new(b) as egui::epaint::text::Blob;
    let them = |fonts: &mut egui::FontDefinitions, ten: &str, du_lieu: FontData| {
        fonts.font_data.insert(ten.into(), Arc::new(du_lieu));
    };
    let bien = |w: f32| FontTweak { coords: VariationCoords::new([(b"wght", w)]), ..Default::default() };
    if let Some(thuong) = tim(tep.thuong).and_then(|d| doc(&d)) {
        let thuong = blob(thuong);
        them(fonts, "chon", FontData::from_blob(thuong.clone(), 0));
        // Không có tệp đậm riêng: dùng chính bản thường (tốt hơn không có phông đã chọn)
        let dam = tim(tep.dam).and_then(|d| doc(&d)).map(blob).unwrap_or(thuong);
        them(fonts, "chon_dam", FontData::from_blob(dam, 0));
        return Some(PhongDaDang { thuong: "chon".into(), dam: "chon_dam".into() });
    }
    // Tệp biến thiên: chữ thường wght 400, đậm 700
    let d = muc_luc.iter().find(|(t, _)| t.ends_with(".ttf") && !t.contains("italic") && tep.bien_thien.iter().any(|tt| t.starts_with(tt)))?;
    let goc = blob(doc(&d.1)?);
    them(fonts, "chon", FontData::from_blob(goc.clone(), 0).tweak(bien(400.0)));
    them(fonts, "chon_dam", FontData::from_blob(goc, 0).tweak(bien(700.0)));
    Some(PhongDaDang { thuong: "chon".into(), dam: "chon_dam".into() })
}

/// Google Sans Flex nhúng trong app (phông mặc định của Cổ điển, giấy phép OFL: `assets/fonts/OFL-GoogleSansFlex.txt`).
/// Hai tệp là bản tĩnh wght 400 / 700 tách từ phông biến thiên của Google Fonts, chỉ giữ chữ Latin và tiếng Việt.
fn dang_ky_google_sans_flex(fonts: &mut egui::FontDefinitions) -> PhongDaDang {
    fonts.font_data.insert("gsf".into(), Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/GoogleSansFlex-Regular.ttf"))));
    fonts.font_data.insert("gsf_dam".into(), Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/GoogleSansFlex-Bold.ttf"))));
    PhongDaDang { thuong: "gsf".into(), dam: "gsf_dam".into() }
}

/// Họ phông chữ theo cỡ của màn Ký số / Red Hat (`ky_so_<i>`, `ky_so_dam_<i>`), cùng thứ tự với `xoa_ghim::gui::phong`.
const SO_NHOM_PHONG: usize = 15;

/// Nạp phông: phông giao diện hệ thống (Arial…) làm dự phòng, họ đậm, họ trang mô phỏng, họ riêng của Xóa ghim / Ký số,
/// rồi đặt phông đã chọn ở `cd` lên đầu. Phông chọn không có trên máy → giữ phông giao diện hiện tại.
fn nap_phong(ctx: &egui::Context, cd: &ChuDe) {
    // Ưu tiên Arial trên mọi hệ điều hành
    const FONT_THUONG: [&str; 5] = [
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    const FONT_DAM: [&str; 5] = [
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/Library/Fonts/Arial Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    let doc = |ds: &[&str]| ds.iter().find_map(|p| std::fs::read(p).ok());
    let mut fonts = egui::FontDefinitions::default();
    let mac_dinh = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_THUONG) {
        fonts.font_data.insert("he_thong".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "he_thong".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("he_thong".into());
    }
    // Họ font đậm: font đậm của hệ thống, rồi tới font thường để không thiếu ký tự
    let mut dam = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or(mac_dinh);
    if let Some(du_lieu) = doc(&FONT_DAM) {
        fonts.font_data.insert("he_thong_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        dam.insert(0, "he_thong_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_DAM.into()), dam.clone());
    // Họ font trang mô phỏng (Sinh mục lục): Times New Roman của hệ thống như văn bản Word; thiếu → font giao diện
    const FONT_TRANG: [&str; 3] = [r"C:\Windows\Fonts\times.ttf", "/System/Library/Fonts/Supplemental/Times New Roman.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"];
    const FONT_TRANG_DAM: [&str; 3] = [r"C:\Windows\Fonts\timesbd.ttf", "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"];
    let mut trang = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_TRANG) {
        fonts.font_data.insert("trang".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang.insert(0, "trang".into());
    }
    // Màn Xóa ghim: phông như prototype (Segoe UI / SF), dự phòng = phông giao diện chung
    let thuong = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    crate::chuc_nang::xoa_ghim::gui::cai_phong(&mut fonts, &thuong, &dam);
    let mut trang_dam = dam;
    if let Some(du_lieu) = doc(&FONT_TRANG_DAM) {
        fonts.font_data.insert("trang_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang_dam.insert(0, "trang_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG.into()), trang);
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG_DAM.into()), trang_dam);
    dat_phong_chon(&mut fonts, cd.phong);
    ctx.set_fonts(fonts);
}

/// Đặt phông `p` lên đầu họ giao diện (Proportional), họ đậm và các họ `ky_so_*` — nơi chữ Red Hat vẽ. Red Hat Text là
/// phông nhúng đã đứng đầu họ `ky_so_*`, chỉ cần thêm vào họ giao diện chung.
fn dat_phong_chon(fonts: &mut egui::FontDefinitions, p: Phong) {
    let Some(da_dang) = (match p {
        Phong::RedHatText => Some(PhongDaDang { thuong: "rh_text".into(), dam: "rh_text_vua".into() }),
        Phong::GoogleSansFlex => Some(dang_ky_google_sans_flex(fonts)),
        _ => dang_ky_phong_he_thong(fonts, p),
    }) else {
        return;
    };
    let ho = |ten: &str| egui::FontFamily::Name(ten.into());
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, da_dang.thuong.clone());
    fonts.families.entry(ho(HO_FONT_DAM)).or_default().insert(0, da_dang.dam.clone());
    if p == Phong::RedHatText {
        return;
    }
    for i in 0..SO_NHOM_PHONG {
        for (tien_to, ten) in [("ky_so", &da_dang.thuong), ("ky_so_dam", &da_dang.dam)] {
            if let Some(dau) = fonts.families.get_mut(&ho(&format!("{tien_to}_{i}"))).and_then(|h| h.first_mut()) {
                *dau = ten.clone();
            }
        }
    }
}

/// Kiểu egui theo chủ đề: cỡ chữ các TextStyle, khoảng cách và chiều cao ô theo mật độ, hiệu ứng, màu nhấn.
fn cap_nhat_kieu(ctx: &egui::Context, cd: &ChuDe) {
    let he_so = cd.he_so_co();
    let sac = MAU_NHAN[usize::from(cd.mau_nhan).min(MAU_NHAN.len() - 1)].1;
    let red_hat = cd.mau == MauGiaoDien::RedHat;
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, FontId};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(15.0 * he_so, Proportional)),
            (TextStyle::Body, FontId::new(12.5 * he_so, Proportional)),
            (TextStyle::Button, FontId::new(12.5 * he_so, Proportional)),
            (TextStyle::Small, FontId::new(11.0 * he_so, Proportional)),
            (TextStyle::Monospace, FontId::new(13.0 * he_so, egui::FontFamily::Monospace)),
        ]
        .into();
        let (khe, dem_nut, cao) = if cd.gon { (4.0, 2.0, 22.0) } else { (6.0, 4.0, 26.0) };
        style.spacing.item_spacing = egui::vec2(khe, khe);
        style.spacing.button_padding = egui::vec2(10.0, dem_nut);
        style.spacing.interact_size.y = cao * (1.0 + (he_so - 1.0) * 0.5);
        style.animation_time = if cd.hieu_ung { 1.0 / 12.0 } else { 0.0 };
        // Mẫu Red Hat: liên kết và vùng chọn chữ theo màu nhấn; Cổ điển giữ tông xám xanh nhạt
        style.visuals.hyperlink_color = if red_hat { sac.chinh } else { CHU };
        style.visuals.selection.bg_fill = if red_hat { crate::giao_dien::rh::tron(sac.chinh, Color32::WHITE, 0.2) } else { Color32::from_rgb(0xCC, 0xE4, 0xF7) };
    });
}

/// Tông xám, font hệ thống có dấu tiếng Việt; áp cho cả chế độ sáng và tối của hệ điều hành. Dùng chủ đề đã `dat` (chưa
/// đặt thì mặc định); từ đó `dat` chỉ làm lại phần đổi.
pub(crate) fn cai_giao_dien(ctx: &egui::Context) {
    let cd = hien_tai(ctx);
    nap_phong(ctx, &cd);
    crate::giao_dien::bieu_tuong::dang_ky_svg(ctx);
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::light();
        let v = &mut style.visuals;
        v.override_text_color = Some(CHU);
        v.panel_fill = NEN;
        v.window_fill = NEN;
        v.extreme_bg_color = Color32::WHITE;
        v.text_edit_bg_color = Some(Color32::WHITE);
        v.faint_bg_color = NEN_XEN_KE; // màu dòng xen kẽ của bảng (striped)
        v.selection.stroke = Stroke::new(1.0, CHU);
        v.window_corner_radius = CornerRadius::same(4);
        v.window_stroke = Stroke::new(1.0, VIEN);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, VIEN_NHAT);
        v.widgets.inactive.weak_bg_fill = NUT;
        v.widgets.inactive.bg_fill = NUT;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
        v.widgets.hovered.weak_bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x78, 0xD7));
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0xCC, 0xE4, 0xF7);
        v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x54, 0x99));
    });
    cap_nhat_kieu(ctx, &cd);
    ctx.set_zoom_factor(f32::from(cd.thu_phong) / 100.0);
    toan_cuc::dat(cd.he_so_co(), cd.bo_tam);
    ctx.data_mut(|d| d.insert_temp(id_da_ap(), cd));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mau_nhan_ky_so_nen_16_dung_alpha() {
        let n = NHAN_KY_SO;
        assert_eq!((n.net, n.dam), (Color32::from_rgb(0xbe, 0x12, 0x3c), Color32::from_rgb(0x9f, 0x12, 0x39)));
        assert_eq!(n.nen_16(), Color32::from_rgba_unmultiplied(0xbe, 0x12, 0x3c, 0x29));
    }

    #[test]
    fn chu_de_mac_dinh_theo_mau_va_cau_hinh() {
        let md = ChuDe::default();
        assert_eq!((md.mau, md.phong, md.co, md.thu_phong), (MauGiaoDien::RedHat, Phong::RedHatText, 14, 100));
        assert_eq!(md.he_so_co(), 1.0);
        // Cấu hình không chọn phông: mặc định theo mẫu
        let co_dien = ChuDe::tu_cau_hinh(&CauHinhGiaoDien { mau: MauGiaoDien::CoDien, ..Default::default() });
        assert_eq!(co_dien.phong, Phong::GoogleSansFlex);
        let chon = ChuDe::tu_cau_hinh(&CauHinhGiaoDien { mau: MauGiaoDien::CoDien, phong: "Arial".into(), co_chu: 16, ..Default::default() });
        assert_eq!((chon.phong, chon.co), (Phong::Arial, 16));
    }

    #[test]
    fn ten_phong_khop_danh_sach_cau_hinh() {
        for (p, ten) in Phong::TAT_CA.into_iter().zip(DS_PHONG) {
            assert_eq!(p.ten(), ten);
            assert_eq!(Phong::tu_ten(ten), Some(p));
        }
        assert_eq!(Phong::tu_ten("Comic Sans"), None);
    }

    #[test]
    fn sac_thai_mac_dinh_la_xanh_red_hat() {
        assert_eq!(MAU_NHAN[0].1.chinh, crate::giao_dien::rh::XANH);
        assert_eq!(MAU_NHAN[0].1.dam, crate::giao_dien::rh::XANH_DAM);
        assert_eq!(MAU_NHAN[0].1.nhat, crate::giao_dien::rh::XANH_NHAT);
    }
}
