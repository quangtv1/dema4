//! Popup "Đầu ra khi tách" (nút Kết quả tách ở hàng thư mục): thư mục gốc / đích, Ghi ra (6 kiểu), Hay dùng, mẫu tên,
//! số bắt đầu, hồ sơ 1 văn bản giữ tên gốc; bên phải là Kết quả xem trước (cây Gốc ↔ Đích hoặc mỗi file một dòng) dựng
//! từ `dau_ra::lap_ke_hoach` — cùng hàm đường dẫn lệnh tách dùng. Sửa trên bản nháp; Lưu mới ghi vào cấu hình.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Shape, Stroke, StrokeKind};

use super::ManTach;
use crate::chung::cau_hinh::CauHinh;
use crate::chuc_nang::tach_van_ban::core::dau_ra::{self, DauRa, GhiRa, HoSoXem, KeHoach, TrangThai};
use crate::chuc_nang::tach_van_ban::core::tach;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};

const M1: &str = "{hoso}.{n}";
const M2: &str = "{hoso}_{n7}";
const M3: &str = "{thumuc}_{hoso}.{n}";

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const VANG: Color32 = rgb(0xf2b84b);
const XANH: Color32 = rgb(0x0066cc);
const DO_FILE: Color32 = rgb(0xc9190b);
const NEN_HS: Color32 = rgb(0xf5f8ff);
const NEN_LOI: Color32 = rgb(0xfff7f6);
const NEN_SANG: Color32 = rgb(0xfff1b8);
const VIEN_SANG: Color32 = rgb(0xf0ab00);
const VIEN_O: Color32 = rgb(0xc7c7c7);
const KE_DONG: Color32 = rgb(0xf0f0f0);
const CAO_DONG: f32 = 26.0;
/// Màu đường cây ở kiểu Đầy đủ.
const MAU_CAY: Color32 = Color32::from_rgb(0xcf, 0xcf, 0xcf);
/// Cao đầu cột trái ("Hay dùng") và đầu Kết quả: bằng nhau để hai đường kẻ dưới liền một mạch.
const CAO_DAU_COT: f32 = 36.0;
/// Nền dải đầu cột (Hay dùng / Kết quả): cùng một màu cho cả hai bên.
const NEN_DAU_COT: Color32 = Color32::from_rgb(0xf7, 0xf7, 0xf7);
/// Lề chữ trong dải đầu cột.
const LE_DAU_COT: f32 = 14.0;

/// Dải đầu cột: nền, kẻ dưới, tiêu đề đậm căn giữa dọc. Trả tâm dọc và mép phải chữ tiêu đề.
fn dai_dau_cot(ui: &egui::Ui, r: Rect, tieu_de: &str) -> (f32, f32) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, NEN_DAU_COT);
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, rh::VIEN_NHAT));
    let g = p.layout_no_wrap(tieu_de.into(), rh::dam(12.0), rh::CHU);
    let x = r.left() + LE_DAU_COT;
    let y = r.center().y;
    let phai = x + g.size().x;
    p.galley(pos2(x, y - g.size().y / 2.0), g, rh::CHU);
    (y, phai)
}
/// Cao tiêu đề, hàng đường dẫn, chân popup.
const CAO_DAU: f32 = 32.0;
const CAO_HANG_DD: f32 = 44.0;
const CAO_CHAN: f32 = 48.0;
/// Rộng ô Kiểu lưu trong popup.
const RONG_KIEU_LUU: f32 = 160.0;

/// Kiểu nhãn trạng thái (viên nền nhạt, viền, chữ đậm).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kieu {
    Moi,
    Loi,
    Xam,
    Hs,
    Vang,
}

impl Kieu {
    fn mau(self) -> (Color32, Color32, Color32) {
        match self {
            Kieu::Moi => (rgb(0xf3faf2), rgb(0x3e8635), rgb(0xbde2b9)),
            Kieu::Loi => (rgb(0xfaeae8), rgb(0x7d1007), rgb(0xf0b4ae)),
            Kieu::Xam => (rgb(0xf5f5f5), rgb(0x4d4d4d), rgb(0xe0e0e0)),
            Kieu::Hs => (rgb(0xe0f0ff), rgb(0x004080), rgb(0xb3d1f0)),
            Kieu::Vang => (rgb(0xfdf7e7), rgb(0x795600), rgb(0xf4dc9a)),
        }
    }

    fn cua(t: TrangThai) -> Kieu {
        match t {
            TrangThai::TaoMoi => Kieu::Moi,
            TrangThai::TrungTen => Kieu::Loi,
            TrangThai::GiuNguyen | TrangThai::SeHoi => Kieu::Xam,
            TrangThai::GhiDeGoc => Kieu::Vang,
        }
    }
}

/// Biến đang làm nổi trong Kết quả (bấm tên chip biến).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sang {
    Hop,
    HoSo,
    VanBan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Loai {
    Rong,
    ThuMuc(Color32),
    File(Color32),
}

/// Một ô Gốc / Đích của cây: cấp thụt, icon, tên.
#[derive(Debug, Clone)]
struct O {
    lv: usize,
    loai: Loai,
    ten: String,
    dam: bool,
}

impl O {
    const RONG: O = O { lv: 0, loai: Loai::Rong, ten: String::new(), dam: false };

    fn tm(lv: usize, mau: Color32, ten: impl Into<String>, dam: bool) -> O {
        O { lv, loai: Loai::ThuMuc(mau), ten: ten.into(), dam }
    }

    fn file(lv: usize, mau: Color32, ten: impl Into<String>, dam: bool) -> O {
        O { lv, loai: Loai::File(mau), ten: ten.into(), dam }
    }
}

/// Đường cây của một ô: `qua` = bit các cấp có đường dọc đi xuyên dòng này (cấp cha còn anh em phía sau),
/// `con_sau` = ô này còn anh em cùng cấp phía sau (đường dọc của nó kéo hết dòng thay vì dừng ở giữa).
#[derive(Debug, Clone, Copy, Default)]
struct Nhanh {
    qua: u64,
    con_sau: bool,
}

/// Dòng của kiểu Đầy đủ.
#[derive(Debug, Clone)]
struct Dong {
    l: O,
    r: O,
    /// Đường cây của ô trái / phải.
    nhanh: [Nhanh; 2],
    mui: bool,
    nhan: Option<(String, Kieu)>,
    nen: Option<Color32>,
    sang: Option<Sang>,
}

/// Dòng của kiểu Rút gọn (mỗi file một dòng).
#[derive(Debug, Clone)]
struct DongGon {
    goc: String,
    thu_muc: String,
    ten: String,
    nhan: &'static str,
    kieu: Kieu,
    nen: Option<Color32>,
}

/// Bản nháp của popup (Huỷ / ✕ bỏ đi, Lưu ghi vào cấu hình).
pub(super) struct HopDauRa {
    pub(super) ghi_ra: GhiRa,
    dich: String,
    pub(super) mau: String,
    bat_dau: String,
    pub(super) giu_ten: bool,
    pub(super) rut_gon: bool,
    /// Lọc danh sách theo trạng thái file (None = tất cả).
    loc: Option<TrangThai>,
    mo_mau: bool,
    sang: Option<Sang>,
    /// Bản đã lưu lúc mở (Kiểu lưu, đích, mẫu, số bắt đầu, giữ tên): khác thì hỏi trước khi thoát.
    ban_dau: (GhiRa, String, String, String, bool),
    /// Đang hỏi "Lưu thay đổi?" khi thoát.
    pub(super) hoi_thoat: bool,
    /// Dòng đã dựng cho (kế hoạch, bộ lọc trạng thái): dựng lại khi một trong hai đổi.
    dong: Option<(usize, Option<TrangThai>, Arc<Vec<Dong>>, Arc<Vec<DongGon>>)>,
}

impl HopDauRa {
    fn chua_luu(&self) -> bool {
        (self.ghi_ra, self.dich.trim(), self.mau.as_str(), self.bat_dau.trim(), self.giu_ten) != (self.ban_dau.0, self.ban_dau.1.trim(), self.ban_dau.2.as_str(), self.ban_dau.3.trim(), self.ban_dau.4)
    }

    fn dau_ra(&self) -> DauRa {
        DauRa { ghi_ra: self.ghi_ra, so_bat_dau: self.bat_dau.trim().parse().unwrap_or(1), giu_ten: self.giu_ten }
    }
}

/// Mẫu hay dùng: một lần bấm đặt cả bộ (Ghi ra, mẫu tên, giữ tên gốc).
/// Icon của từng mẫu hay dùng (cùng thứ tự `SAN`).
const ICON_SAN: [&str; 4] = ["rh_thu_muc", "goi", "nap_chong", "lam_moi"];
/// Lề ngang trong cột trái.
const LE_TRAI: f32 = 14.0;

const SAN: [(&str, GhiRa, &str, bool); 4] = [
    ("Tuỳ chỉnh", GhiRa::TheoHoSo, M1, false),
    ("Dồn một thư mục", GhiRa::DonChung, M3, false),
    ("Cạnh file gốc", GhiRa::CanhGocThuMuc, M1, false),
    ("Cạnh gốc, ghi đè", GhiRa::GhiDe, M1, true),
];

fn mo_ta_san(i: usize, ten_dich: &str) -> String {
    match i {
        0 => format!("Tự chọn kiểu lưu, mẫu tên · {ten_dich}"),
        1 => format!("Tất cả vào {ten_dich}, tên kèm hộp"),
        2 => "Mỗi hồ sơ một thư mục con cạnh file".into(),
        _ => "Hồ sơ không tách thì ghi đè file gốc".into(),
    }
}

/// Tên cuối của đường dẫn (thư mục / file).
fn ten_cuoi(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// Các phần thư mục của `p` tương đối với `goc` (`p` ngoài `goc` → rỗng).
fn phan_tuong_doi(p: &Path, goc: &Path) -> Vec<String> {
    p.strip_prefix(goc).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Cây Gốc ↔ Đích cùng cấp: gốc, phông / hộp, hồ sơ, rồi các file đích của hồ sơ.
fn dung_cay(nguon: &Path, ra: &Path, kh: &KeHoach, ghi_ra: GhiRa, loc: Option<TrangThai>) -> Vec<Dong> {
    let canh = ghi_ra.canh_goc();
    let goc = if canh { nguon } else { ra };
    let tm_hs = matches!(ghi_ra, GhiRa::TheoHoSo | GhiRa::CanhGocThuMuc);
    let giu_cay = ghi_ra != GhiRa::DonChung;
    let la_moi = |p: &Path| kh.thu_muc_moi.contains(p);
    let mut cay = Vec::new();
    let them = |cay: &mut Vec<Dong>, l: O, r: O, nhan: Option<(String, Kieu)>, nen: Option<Color32>, mui: bool, sang: Option<Sang>| cay.push(Dong { l, r, nhanh: [Nhanh::default(); 2], mui, nhan, nen, sang });
    let moi = |c: bool, chu: &str| c.then(|| (chu.to_string(), Kieu::Moi));
    them(&mut cay, O::tm(0, VANG, ten_cuoi(nguon), true), O::tm(0, VANG, ten_cuoi(goc), true), moi(la_moi(goc), "thư mục mới"), Some(rh::XAM_NEN), false, None);
    // File đích theo hồ sơ (kế hoạch giữ thứ tự hồ sơ)
    let mut cua: Vec<Vec<usize>> = vec![Vec::new(); kh.ho_so.len()];
    for (k, f) in kh.file.iter().enumerate() {
        cua[f.ho_so].push(k);
    }
    let mut da_co: HashSet<Vec<String>> = HashSet::new();
    for (i, h) in kh.ho_so.iter().enumerate() {
        // Lọc trạng thái: chỉ giữ hồ sơ có file mang trạng thái đó, và chỉ các file đó
        let hop = |k: &usize| loc.is_none_or(|t| kh.file[*k].trang_thai == t);
        if !cua[i].iter().any(hop) {
            continue;
        }
        let phan = phan_tuong_doi(h.pdf.parent().unwrap_or(nguon), nguon);
        for k in 0..phan.len() {
            let khoa = phan[..=k].to_vec();
            if !da_co.insert(khoa) {
                continue;
            }
            let ten = &phan[k];
            let p = phan[..=k].iter().fold(goc.to_path_buf(), |d, t| d.join(t));
            let r = if giu_cay { O::tm(k + 1, VANG, ten.clone(), false) } else { O::RONG };
            them(&mut cay, O::tm(k + 1, VANG, ten.clone(), false), r, moi(giu_cay && la_moi(&p), "thư mục mới"), None, false, (k + 1 == phan.len()).then_some(Sang::Hop));
        }
        let lv = phan.len() + 1;
        let lv_f = if !giu_cay { 1 } else if tm_hs { lv + 1 } else { lv };
        let ten_file = ten_cuoi(&h.pdf);
        let ten_hs = h.pdf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let tm = dau_ra::thu_muc_van_ban(nguon, ra, &h.pdf, ghi_ra);
        let nhan_hs = || if la_moi(&tm) { "hồ sơ · mới" } else { "hồ sơ" };
        let dong_file = |cay: &mut Vec<Dong>, k: usize| {
            let f = &kh.file[k];
            let kieu = Kieu::cua(f.trang_thai);
            let mau = if kieu == Kieu::Xam { rh::CHU_MO } else { DO_FILE };
            them(cay, O::RONG, O::file(lv_f, mau, ten_cuoi(&f.duong_dan), false), Some((f.trang_thai.chu().to_string(), kieu)), (kieu == Kieu::Loi).then_some(NEN_LOI), false, Some(Sang::VanBan));
        };
        if canh {
            // File gốc vẫn nằm trong thư mục đích: hiện cùng dòng bên phải; ghi đè / giữ nguyên gộp làm một dòng
            let trung = cua[i].iter().copied().find(|&k| dau_ra::khoa(&kh.file[k].duong_dan) == dau_ra::khoa(&h.pdf));
            let nhan = trung.map_or(("file gốc · giữ".to_string(), Kieu::Xam), |k| (kh.file[k].trang_thai.chu().to_string(), Kieu::cua(kh.file[k].trang_thai)));
            them(&mut cay, O::file(lv, DO_FILE, ten_file.clone(), true), O::file(lv, rh::CHU_MO, ten_file, true), Some(nhan), Some(NEN_HS), true, Some(Sang::HoSo));
            if tm_hs {
                them(&mut cay, O::RONG, O::tm(lv, XANH, ten_hs, true), Some((nhan_hs().to_string(), Kieu::Hs)), Some(NEN_HS), false, Some(Sang::HoSo));
            }
            for &k in cua[i].iter().filter(|&&k| Some(k) != trung && hop(&k)) {
                dong_file(&mut cay, k);
            }
            continue;
        }
        let (r, nhan) = if tm_hs {
            (O::tm(lv, XANH, ten_hs, true), (nhan_hs().to_string(), Kieu::Hs))
        } else {
            (O::RONG, (if h.nguyen_ven { "chép nguyên".to_string() } else { format!("{} văn bản", h.so_van_ban) }, Kieu::Xam))
        };
        them(&mut cay, O::file(lv, DO_FILE, ten_file, true), r, Some(nhan), Some(NEN_HS), tm_hs, Some(Sang::HoSo));
        for &k in cua[i].iter().filter(|k| hop(k)) {
            dong_file(&mut cay, k);
        }
    }
    gan_nhanh(&mut cay);
    cay
}

/// Tính đường cây cho cả hai bên bằng một lượt quét ngược: `sau[k]` = còn ô cấp k phía dưới trước khi gặp ô cấp nhỏ hơn.
fn gan_nhanh(cay: &mut [Dong]) {
    for ben in 0..2 {
        let mut sau: u64 = 0;
        for d in cay.iter_mut().rev() {
            let o = if ben == 0 { &d.l } else { &d.r };
            if o.loai == Loai::Rong {
                d.nhanh[ben] = Nhanh { qua: sau, con_sau: false };
                continue;
            }
            let lv = o.lv.min(63);
            let duoi = (1u64 << lv) - 1;
            d.nhanh[ben] = Nhanh { qua: sau & duoi, con_sau: sau & (1 << lv) != 0 };
            sau = (sau & duoi) | (1 << lv);
        }
    }
}

/// Vẽ đường cây của ô (dọc dưới icon cha, ngang vào icon) trong dòng [`tren`, `duoi`].
fn ve_nhanh(p: &egui::Painter, o: &O, n: Nhanh, x: f32, tren: f32, duoi: f32) {
    let net = Stroke::new(1.0, MAU_CAY);
    let gx = |k: usize| x + (k as f32 - 1.0) * 18.0 + 7.5;
    for k in 1..64usize {
        if n.qua & (1 << k) != 0 && (o.loai == Loai::Rong || k < o.lv) {
            p.vline(gx(k).round() + 0.5, tren..=duoi, net);
        }
    }
    if o.loai == Loai::Rong || o.lv == 0 {
        return;
    }
    let (gxl, y) = (gx(o.lv).round() + 0.5, ((tren + duoi) / 2.0).round() + 0.5);
    p.vline(gxl, tren..=if n.con_sau { duoi } else { y }, net);
    p.hline(gxl..=x + o.lv as f32 * 18.0 - 2.0, y, net);
}

/// Mỗi file một dòng: hồ sơ gốc | thư mục / tên file tạo ra | trạng thái.
fn dung_gon(nguon: &Path, ra: &Path, kh: &KeHoach, ghi_ra: GhiRa, loc: Option<TrangThai>) -> Vec<DongGon> {
    let goc = if ghi_ra.canh_goc() { nguon } else { ra };
    let ten_goc = ten_cuoi(goc);
    kh.file
        .iter()
        .filter(|f| loc.is_none_or(|t| f.trang_thai == t))
        .enumerate()
        .map(|(i, f)| {
            let pdf = &kh.ho_so[f.ho_so].pdf;
            // Hồ sơ gốc kèm tên thư mục gốc đang quét: Gốc/HOP 1/4766.pdf
            let mut g = vec![ten_cuoi(nguon)];
            g.extend(phan_tuong_doi(pdf.parent().unwrap_or(nguon), nguon));
            g.push(ten_cuoi(pdf));
            let mut tm = vec![ten_goc.clone()];
            tm.extend(phan_tuong_doi(f.duong_dan.parent().unwrap_or(goc), goc));
            let kieu = Kieu::cua(f.trang_thai);
            DongGon {
                goc: g.join("/"),
                thu_muc: format!("{}/", tm.join("/")),
                ten: ten_cuoi(&f.duong_dan),
                nhan: f.trang_thai.chu(),
                kieu,
                nen: if kieu == Kieu::Loi { Some(NEN_LOI) } else if i % 2 == 1 { Some(rh::XAM_NEN) } else { None },
            }
        })
        .collect()
}

/// Ô nhập kiểu prototype: nền trắng, viền xám bo 6, chữ cách mép 9. `bat = false`: nền xám, chỉ hiện `chu_tat`.
fn o_nhap(ui: &mut egui::Ui, r: Rect, s: &mut String, font: egui::FontId, bat: bool, chu_tat: &str, le_phai: f32, ten: &str) -> egui::Response {
    let p = ui.painter();
    if !bat {
        p.rect(r, 6.0, rgb(0xf2f2f2), Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
        let g = rh::cat(p, chu_tat, font, rh::CHU_MO, r.width() - 18.0, false);
        p.galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, rh::CHU_MO);
        return ui.interact(r, ui.scope_id().with(("o_tat", ten)), Sense::hover());
    }
    p.rect(r, 6.0, Color32::WHITE, Stroke::new(1.0, VIEN_O), StrokeKind::Inside);
    let vung = Rect::from_min_max(pos2(r.left() + 9.0, r.top()), pos2(r.right() - 9.0 - le_phai, r.bottom()));
    let o = egui::TextEdit::singleline(s).frame(egui::Frame::NONE).font(font).margin(egui::Margin::ZERO).align(Align2::LEFT_CENTER).desired_width(vung.width());
    // Ô gõ vẽ trong ui con không chiếm chỗ ở ui cha: TextEdit cao tối thiểu theo interact_size (có thể > ô 28–30 px)
    // sẽ nong khung cha, làm popup cao lên khi ô Đích chuyển từ tắt sang bật
    let mut con = ui.new_child(egui::UiBuilder::new().id_salt(("o_nhap", ten)).max_rect(vung).layout(egui::Layout::left_to_right(egui::Align::Center)));
    con.spacing_mut().interact_size.y = vung.height();
    let ph = con.put(vung, o);
    if ph.has_focus() {
        ui.painter().rect_stroke(r.expand(1.0), 7.0, Stroke::new(2.0, XANH), StrokeKind::Outside);
    }
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, ten));
    ph
}

/// Viên nhãn trạng thái tại mép trái `x`, căn giữa `y`.
fn ve_nhan(p: &egui::Painter, x: f32, y: f32, chu: &str, kieu: Kieu) {
    let (nen, mau, vien) = kieu.mau();
    let g = p.layout_no_wrap(chu.to_string(), rh::dam(10.5), mau);
    let r = Rect::from_min_size(pos2(x, y - (g.size().y + 2.0) / 2.0), vec2(g.size().x + 14.0, g.size().y + 2.0));
    p.rect(r, r.height() / 2.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, mau);
}

/// Icon thư mục đặc (17 px) theo SVG của prototype.
fn ve_thu_muc(p: &egui::Painter, goc: egui::Pos2, co: f32, mau: Color32) {
    let k = co / 24.0;
    let d = |x: f32, y: f32| pos2(goc.x + x * k, goc.y + y * k);
    p.add(Shape::convex_polygon(vec![d(2.0, 7.5), d(2.0, 6.5), d(3.5, 5.0), d(8.5, 5.0), d(10.5, 7.0), d(10.5, 7.5)], mau, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(d(2.0, 7.0), d(22.0, 20.0)), 1.5 * k, mau);
}

/// Icon file viền (16 px) theo SVG của prototype.
fn ve_file(p: &egui::Painter, goc: egui::Pos2, co: f32, mau: Color32) {
    let k = co / 24.0;
    let d = |x: f32, y: f32| pos2(goc.x + x * k, goc.y + y * k);
    p.add(Shape::convex_polygon(vec![d(6.0, 2.5), d(14.0, 2.5), d(18.5, 7.0), d(18.5, 21.0), d(18.0, 21.5), d(6.0, 21.5), d(5.5, 21.0), d(5.5, 3.0)], Color32::WHITE, Stroke::new(1.5 * k, mau)));
}

/// Ô Gốc / Đích: thụt 18 px mỗi cấp, icon cách tên 7.
fn ve_o(p: &egui::Painter, o: &O, x: f32, y: f32, rong: f32) {
    let mut x0 = x + o.lv as f32 * 18.0;
    match o.loai {
        Loai::Rong => return,
        Loai::ThuMuc(m) => {
            ve_thu_muc(p, pos2(x0, y - 7.5), 15.0, m);
            x0 += 15.0 + 6.0;
        }
        Loai::File(m) => {
            ve_file(p, pos2(x0, y - 7.0), 14.0, m);
            x0 += 14.0 + 6.0;
        }
    }
    let f = if o.dam { rh::dam(11.5) } else { rh::chu(11.5) };
    let g = rh::cat(p, &o.ten, f, rh::CHU, (x + rong - x0).max(10.0), false);
    p.galley(pos2(x0, y - g.size().y / 2.0), g, rh::CHU);
}

/// Chữ một dòng theo đoạn (chữ, phông, màu, nền làm nổi), cắt "…" cho vừa `rong`.
fn chu_doan(p: &egui::Painter, doan: &[(&str, egui::FontId, Color32, Option<Color32>)], rong: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    for (chu, f, mau, nen) in doan {
        job.append(chu, 0.0, egui::TextFormat { font_id: f.clone(), color: *mau, background: nen.unwrap_or(Color32::TRANSPARENT), ..Default::default() });
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(rong.max(10.0));
    p.layout_job(job)
}

impl ManTach {
    /// Kế hoạch đầu ra của thư mục đang mở theo `mau` / `dr` / `ra` (nhớ 2 bản gần nhất: thanh dưới dùng cấu hình đã
    /// lưu, popup dùng bản nháp). `None` khi chưa phân tích.
    pub(super) fn ke_hoach_dau_ra(&mut self, mau: &str, dr: &DauRa, ra: &Result<PathBuf, String>) -> Option<Arc<KeHoach>> {
        let (phien, b) = (self.phien.as_ref()?, self.bang.as_ref()?);
        let mut bam = std::collections::hash_map::DefaultHasher::new();
        (self.thu_muc.trim(), b.phien_ban, mau, dr, ra).hash(&mut bam);
        (0..b.ho_so.len()).map(|i| b.xoa_ghim(i).len()).sum::<usize>().hash(&mut bam);
        let khoa = bam.finish();
        if let Some((_, kh)) = self.ke_hoach_nho.iter().find(|(k, _)| *k == khoa) {
            return Some(kh.clone());
        }
        let ds: Vec<HoSoXem> = phien
            .ho_so
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let d = b.van_ban(i);
                HoSoXem { pdf: h.pdf.clone(), so_van_ban: d.van_ban.len(), nguyen_ven: d.nguyen_ven && b.xoa_ghim(i).is_empty() }
            })
            .collect();
        let nguon = PathBuf::from(self.thu_muc.trim());
        let kh = Arc::new(dau_ra::lap_ke_hoach(&nguon, ra.as_ref().map(PathBuf::as_path).map_err(String::as_str), &ds, mau, dr));
        self.ke_hoach_nho.insert(0, (khoa, kh.clone()));
        self.ke_hoach_nho.truncate(2);
        Some(kh)
    }

    /// Kế hoạch theo cấu hình đã lưu (thanh dưới, nút Tách).
    pub(super) fn ke_hoach_cfg(&mut self, cfg: &CauHinh) -> Option<Arc<KeHoach>> {
        let ra = cfg.thu_muc_dich_tach(Path::new(self.thu_muc.trim()));
        self.ke_hoach_dau_ra(&cfg.mau_ten, &cfg.dau_ra(), &ra)
    }

    /// Lý do khoá Tách do đầu ra (mẫu thiếu `{n}`, trùng tên); lỗi thư mục đích báo ở `ly_do_khoa_tach`.
    pub(super) fn ly_do_khoa_dau_ra(&mut self, cfg: &CauHinh) -> Option<String> {
        let kh = self.ke_hoach_cfg(cfg)?;
        if kh.thieu_n {
            return Some("Mẫu tên cần có {n} — mở Kết quả tách để sửa".into());
        }
        (kh.so_trung > 0).then(|| format!("{} file trùng tên — mở Kết quả tách để sửa", kh.so_trung))
    }

    /// Nạp bản nháp từ cấu hình đã lưu.
    fn mo_hop_dau_ra(&mut self, cfg: &CauHinh) {
        let nguon = PathBuf::from(self.thu_muc.trim());
        let dich = if !cfg.thu_muc_dich.trim().is_empty() {
            cfg.thu_muc_dich.clone()
        } else {
            let cha = cfg.thu_muc_ra.trim();
            tach::thu_muc_ra(&nguon, (!cha.is_empty()).then(|| Path::new(cha))).map(|p| p.display().to_string()).unwrap_or_default()
        };
        let ban_dau = (cfg.ghi_ra, dich.clone(), cfg.mau_ten.clone(), cfg.so_bat_dau.to_string(), cfg.giu_ten_1vb);
        self.hop_dau_ra = Some(HopDauRa { ghi_ra: cfg.ghi_ra, dich, mau: cfg.mau_ten.clone(), bat_dau: cfg.so_bat_dau.to_string(), giu_ten: cfg.giu_ten_1vb, rut_gon: false, loc: None, mo_mau: false, sang: None, ban_dau, hoi_thoat: false, dong: None });
    }

    /// Ghi bản nháp vào cấu hình. Đích dạng `<cha>/<nguồn>_vanban` lưu thành thư mục cha (đổi thư mục nguồn vẫn theo
    /// tên nguồn); đích khác lưu nguyên đường dẫn.
    fn luu_dau_ra(&mut self, h: &HopDauRa, cfg: &mut CauHinh) {
        let nguon = PathBuf::from(self.thu_muc.trim());
        cfg.ghi_ra = h.ghi_ra;
        cfg.mau_ten = h.mau.clone();
        cfg.so_bat_dau = h.dau_ra().so_bat_dau;
        cfg.giu_ten_1vb = h.giu_ten;
        cfg.da_chon_dau_ra = true;
        if !h.ghi_ra.canh_goc() {
            let dich = h.dich.trim();
            let p = Path::new(dich);
            let ten_md = nguon.file_name().map(|t| format!("{}_vanban", t.to_string_lossy()));
            if dich.is_empty() {
                cfg.thu_muc_dich.clear();
            } else if ten_md.is_some_and(|t| p.file_name().is_some_and(|f| f.to_string_lossy() == t)) {
                let cha = p.parent().unwrap_or(Path::new(""));
                cfg.thu_muc_ra = if Some(cha) == nguon.parent() { String::new() } else { cha.display().to_string() };
                cfg.thu_muc_dich.clear();
            } else {
                cfg.thu_muc_dich = dich.to_string();
            }
        }
        self.cfg_doi = true;
        self.bao(format!("Đầu ra: {} · {}", h.ghi_ra.ten(), h.mau));
    }

    /// Vẽ popup (mỗi khung). Bấm nút Kết quả tách đặt `mo_dau_ra`.
    pub(super) fn hop_dau_ra_ve(&mut self, ctx: &egui::Context, cfg: &mut CauHinh) {
        if std::mem::take(&mut self.mo_dau_ra) {
            self.mo_hop_dau_ra(cfg);
        }
        let Some(mut h) = self.hop_dau_ra.take() else { return };
        let nguon = PathBuf::from(self.thu_muc.trim());
        let dr = h.dau_ra();
        let ra = dau_ra::thu_muc_dich(&nguon, &cfg.thu_muc_ra, &h.dich, h.ghi_ra);
        let kh = self.ke_hoach_dau_ra(&h.mau, &dr, &ra).unwrap_or_default();
        let ra_p = ra.clone().unwrap_or_else(|_| PathBuf::from(h.dich.trim()));
        // Dòng Kết quả: dựng lại khi kế hoạch hoặc bộ lọc đổi
        let khoa_kh = Arc::as_ptr(&kh) as usize;
        if !h.dong.as_ref().is_some_and(|d| d.0 == khoa_kh && d.1 == h.loc) {
            h.dong = Some((khoa_kh, h.loc, Arc::new(dung_cay(&nguon, &ra_p, &kh, h.ghi_ra, h.loc)), Arc::new(dung_gon(&nguon, &ra_p, &kh, h.ghi_ra, h.loc))));
        }
        let (cay, gon) = h.dong.as_ref().map(|d| (d.2.clone(), d.3.clone())).unwrap();
        let so_pdf = self.phien.as_ref().map_or(0, |p| p.ho_so.len());
        let mau_vd = kh.ho_so.first().map(|x| x.pdf.clone());
        let mut lenh: Option<bool> = None;
        let khung = egui::Frame::new().fill(Color32::WHITE).corner_radius(16).shadow(egui::Shadow { offset: [0, 16], blur: 48, spread: 0, color: Color32::from_black_alpha(77) });
        egui::Modal::new(egui::Id::unique("tach_dau_ra")).frame(khung).backdrop_color(Color32::from_rgba_unmultiplied(21, 21, 21, 128)).show(ctx, |ui| {
            let man = ui.ctx().content_rect();
            // Cửa sổ nhỏ: popup co theo (cách mép 16), cột trái co tới 250
            let w = 1080f32.min(man.width() - 32.0).max(560.0);
            let rong_trai = (w * 0.25).clamp(236.0, 272.0);
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.visuals_mut().override_text_color = Some(rh::CHU);
            // Tiêu đề
            let (r, _) = ui.allocate_exact_size(vec2(w, CAO_DAU), Sense::hover());
            let p = ui.painter();
            p.text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, "Đầu ra khi tách", rh::dam(13.0), rh::CHU);
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, rh::VIEN_NHAT));
            let o_x = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), vec2(24.0, 24.0));
            if rh::nut_icon(ui, o_x, ui.scope_id().with("dr_dong"), "rh_x", "Đóng (Esc)").clicked() {
                lenh = Some(false);
            }
            self.hang_duong_dan(ui, &mut h, &nguon, so_pdf, w);
            // Thân: cột trái (Hay dùng, Đặt tên file) | Kết quả
            let nen = ui.painter().add(Shape::Noop);
            // Thân cao cố định (chỉ theo cửa sổ): đổi kiểu lưu, lọc, cảnh báo không làm popup co giãn
            let cao_than = (man.height() - 32.0 - CAO_DAU - CAO_HANG_DD - CAO_CHAN - 70.0).clamp(300.0, 440.0);
            // Thân là một khung cố định (rộng w, cao cao_than): nội dung mỗi cột vẽ trong khung riêng có cắt mép, nên
            // đổi Hay dùng / lọc / cảnh báo chỉ làm danh sách cuộn, popup không đổi cỡ và không xê dịch
            let (than, _) = ui.allocate_exact_size(vec2(w, cao_than), Sense::hover());
            let tr = Rect::from_min_size(than.min, vec2(rong_trai, cao_than));
            let o_phai = Rect::from_min_max(pos2(tr.right(), than.top()), than.max);
            ui.painter().set(nen, Shape::rect_filled(tr, 0.0, rh::XAM_NEN));
            let mut trai = ui.new_child(egui::UiBuilder::new().max_rect(tr).layout(egui::Layout::top_down(egui::Align::Min)));
            trai.set_clip_rect(tr);
            egui::ScrollArea::vertical().id_salt("dr_cot_trai").max_height(cao_than).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut trai, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: LE_TRAI as i8, right: LE_TRAI as i8, top: 0, bottom: 16 }).show(ui, |ui| {
                    ui.set_width(rong_trai - 2.0 * LE_TRAI);
                    ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
                    cot_trai(ui, &mut h, &ra_p, mau_vd.as_deref());
                });
            });
            let mut phai = ui.new_child(egui::UiBuilder::new().max_rect(o_phai).layout(egui::Layout::top_down(egui::Align::Min)));
            phai.set_clip_rect(o_phai);
            phai.spacing_mut().item_spacing = vec2(0.0, 0.0);
            phai.set_width(o_phai.width());
            ket_qua(&mut phai, &mut h, &kh, &cay, &gon, cao_than);
            // Vạch ngăn cột chỉ chạy dưới dải đầu cột, không chạm hàng Gốc / Đích
            ui.painter().vline(tr.right() - 0.5, (tr.top() + CAO_DAU_COT)..=tr.bottom(), Stroke::new(1.0, rh::VIEN_NHAT));
            // Chân
            let (r, _) = ui.allocate_exact_size(vec2(w, CAO_CHAN), Sense::hover());
            let p = ui.painter();
            p.hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, rh::VIEN_NHAT));
            p.text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, "Cấu hình được nhớ cho các lần tách sau.", rh::chu(11.5), rh::CHU_PHU);
            let f_luu = rh::dam(12.0);
            let rong_luu = rh::rong_nut(ui.painter(), "Lưu", &f_luu, None, 20.0);
            let r_luu = Rect::from_min_size(pos2(r.right() - 20.0 - rong_luu, r.center().y - 15.0), vec2(rong_luu, 30.0));
            let mau_hop_le = tach::kiem_mau_ten(&h.mau).is_ok();
            let ph_luu = rh::nut(ui, r_luu, ui.scope_id().with("dr_luu"), "Lưu", None, f_luu, KieuNut::Chinh, mau_hop_le);
            if ph_luu.on_disabled_hover_text("Mẫu tên cần có {n}").clicked() {
                lenh = Some(true);
            }
            let f_huy = rh::chu(12.0);
            let rong_huy = rh::rong_nut(ui.painter(), "Huỷ", &f_huy, None, 16.0);
            let r_huy = Rect::from_min_size(pos2(r_luu.left() - 8.0 - rong_huy, r.center().y - 15.0), vec2(rong_huy, 30.0));
            if rh::nut(ui, r_huy, ui.scope_id().with("dr_huy"), "Huỷ", None, f_huy, KieuNut::Vien, true).clicked() {
                lenh = Some(false);
            }
        });
        if lenh.is_none() && !h.mo_mau && !h.hoi_thoat && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            lenh = Some(false);
        }
        // Thoát khi còn thay đổi chưa lưu: hỏi trước
        if lenh == Some(false) && h.chua_luu() {
            h.hoi_thoat = true;
            lenh = None;
        }
        if h.hoi_thoat {
            use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
            let nut = [NutHop::moi("Ở lại", KieuNutHop::Vien), NutHop::moi("Không lưu", KieuNutHop::Do), NutHop::moi("Lưu", KieuNutHop::Chinh)];
            let luu_duoc = tach::kiem_mau_ten(&h.mau).is_ok();
            let than = if luu_duoc { "Cấu hình đầu ra đã đổi so với lần lưu trước. Lưu lại trước khi đóng?" } else { "Cấu hình đầu ra đã đổi nhưng mẫu tên thiếu {n} nên chưa lưu được." };
            match ht::hop(ctx, "tach_dau_ra_hoi_thoat", "Lưu thay đổi?", |ui| ht::bao(ui, KieuBao::Vang, than), "", &nut[..if luu_duoc { 3 } else { 2 }]) {
                Some(KetQuaHop::Nut(2)) => lenh = Some(true),
                Some(KetQuaHop::Nut(1)) => lenh = Some(false),
                Some(_) => h.hoi_thoat = false,
                None => {}
            }
        }
        match lenh {
            Some(true) => self.luu_dau_ra(&h, cfg),
            Some(false) => {}
            None => self.hop_dau_ra = Some(h),
        }
    }

    /// Hàng Gốc (chỉ xem) · Đích + Chọn · Kiểu lưu (cùng ô với hàng thư mục của màn Tách, ở đây sửa
    /// trên bản nháp).
    fn hang_duong_dan(&mut self, ui: &mut egui::Ui, h: &mut HopDauRa, nguon: &Path, so_pdf: usize, w: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(w, CAO_HANG_DD), Sense::hover());
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, rh::VIEN_NHAT));
        let f = rh::chu(12.5);
        let rong_chu = |chu: &str| ui.painter().layout_no_wrap(chu.into(), f.clone(), rh::CHU).size().x;
        let (l1, l2, l3) = (rong_chu("Gốc"), rong_chu("Đích"), rong_chu("Kiểu lưu"));
        let rong_chon = rh::rong_nut(ui.painter(), "Chọn", &f, Some(14.0), 16.0);
        let (trong, phai) = (r.left() + 20.0, r.right() - 20.0);
        let co_dinh = l1 + 10.0 + 10.0 + 8.0 + l2 + 10.0 + 10.0 + rong_chon + 10.0 + 12.0 + l3 + 10.0 + RONG_KIEU_LUU;
        let o = ((phai - trong - co_dinh) / 2.0).max(80.0);
        let y = r.center().y;
        let p = ui.painter();
        let mut x = trong;
        p.text(pos2(x, y), Align2::LEFT_CENTER, "Gốc", f.clone(), rh::CHU);
        x += l1 + 10.0;
        let o1 = Rect::from_min_size(pos2(x, y - 15.0), vec2(o, 30.0));
        p.rect(o1, 6.0, rgb(0xf2f2f2), Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
        let g_so = p.layout_no_wrap(format!("{so_pdf} PDF"), rh::chu(11.5), rh::CHU_PHU);
        let g = rh::cat(p, &nguon.display().to_string(), f.clone(), rh::CHU_PHU, o - 18.0 - g_so.size().x - 8.0, true);
        p.galley(pos2(o1.left() + 9.0, y - g.size().y / 2.0), g, rh::CHU_PHU);
        p.galley(pos2(o1.right() - 9.0 - g_so.size().x, y - g_so.size().y / 2.0), g_so, rh::CHU_PHU);
        ui.interact(o1, ui.scope_id().with("dr_goc"), Sense::hover()).on_hover_text("Thư mục đang tách; đổi ở màn Tách");
        x = o1.right() + 10.0 + 8.0;
        ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, "Đích", f.clone(), rh::CHU);
        x += l2 + 10.0;
        let canh = h.ghi_ra.canh_goc();
        let o2 = Rect::from_min_size(pos2(x, y - 15.0), vec2(o, 30.0));
        o_nhap(ui, o2, &mut h.dich, f.clone(), !canh, "Thư mục chứa từng file gốc", 0.0, "Đích");
        x = o2.right() + 10.0;
        let r_chon = Rect::from_min_size(pos2(x, y - 15.0), vec2(rong_chon, 30.0));
        if rh::nut(ui, r_chon, ui.scope_id().with("dr_chon"), "Chọn", Some(("rh_thu_muc", 14.0)), f.clone(), KieuNut::VienXanh, !canh).clicked() {
            let mut hop = rfd::FileDialog::new().set_title("Chọn thư mục lưu văn bản tách");
            let dau = PathBuf::from(h.dich.trim());
            if let Some(d) = dau.ancestors().find(|d| d.is_dir()) {
                hop = hop.set_directory(d);
            }
            if let Some(p) = hop.pick_folder() {
                h.dich = p.display().to_string();
            }
        }
        x = r_chon.right() + 10.0 + 12.0;
        ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, "Kiểu lưu", f.clone(), rh::CHU);
        x += l3 + 10.0;
        o_kieu_luu(ui, Rect::from_min_size(pos2(x, y - 15.0), vec2(RONG_KIEU_LUU, 30.0)), &mut h.ghi_ra, &mut h.giu_ten, true);
    }
}

/// Ô chọn Kiểu lưu (2 nhóm, 6 kiểu) vẽ trong `o`. Chọn kiểu Ghi đè bật giữ tên gốc, kiểu khác tắt. Trả `true` khi đổi.
pub(super) fn o_kieu_luu(ui: &mut egui::Ui, o: Rect, ghi_ra: &mut GhiRa, giu_ten: &mut bool, bat: bool) -> bool {
    let ph = ui.interact(o, ui.scope_id().with("dr_ghi_ra"), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, bat, "Kiểu lưu"));
    let mau = if bat { rh::CHU } else { rh::CHU_MO };
    let p = ui.painter();
    p.rect(o, 6.0, if bat { Color32::WHITE } else { rgb(0xf2f2f2) }, Stroke::new(1.0, if bat && ph.hovered() { XANH } else { VIEN_O }), StrokeKind::Inside);
    let g = rh::cat(p, ghi_ra.ten(), rh::chu(12.5), mau, o.width() - 40.0, false);
    p.galley(pos2(o.left() + 9.0, o.center().y - g.size().y / 2.0), g, mau);
    icon_svg::ve_net(ui, Rect::from_center_size(pos2(o.right() - 16.5, o.center().y), vec2(11.0, 11.0)), "chev_xuong", Some(mau), 2.5);
    if !bat {
        return false;
    }
    let ph = ph.on_hover_text(ghi_ra.mo_ta()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let rong = o.width().max(180.0);
    let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN_O)).corner_radius(8).inner_margin(4).shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(38) });
    let mut doi = false;
    egui::Popup::menu(&ph).width(rong).frame(khung).align(egui::RectAlign::BOTTOM_START).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for (nhom, ds) in [("Vào thư mục đích", &GhiRa::TAT_CA[..3]), ("Cạnh file gốc", &GhiRa::TAT_CA[3..])] {
            let (r, _) = ui.allocate_exact_size(vec2(rong - 8.0, 26.0), Sense::hover());
            ui.painter().text(pos2(r.left() + 8.0, r.center().y + 2.0), Align2::LEFT_CENTER, nhom, rh::dam(11.5), rh::CHU_PHU);
            for &g in ds {
                let (r, ph) = ui.allocate_exact_size(vec2(rong - 8.0, 30.0), Sense::click());
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, g == *ghi_ra, g.ten()));
                let nen = if g == *ghi_ra { rh::XANH_NHAT } else if ph.hovered() { rh::XAM } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(r, 6.0, nen);
                ui.painter().text(pos2(r.left() + 18.0, r.center().y), Align2::LEFT_CENTER, g.ten(), rh::chu(12.5), rh::CHU);
                if ph.on_hover_text(g.mo_ta()).clicked() {
                    doi = g != *ghi_ra;
                    *ghi_ra = g;
                    *giu_ten = g == GhiRa::GhiDe;
                    ui.close();
                }
            }
        }
    });
    doi
}

/// Cột trái: đầu khối "Hay dùng" cao bằng đầu khối Kết quả, danh sách 4 mẫu (icon + tên + mô tả), rồi Đặt tên file
/// (mẫu tên + gợi ý, chip biến, số bắt đầu, giữ tên gốc). Nhãn đặt trên ô cho cột hẹp dễ đọc.
fn cot_trai(ui: &mut egui::Ui, h: &mut HopDauRa, ra: &Path, mau_vd: Option<&Path>) {
    let rong = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    // Khớp đúng một trong 3 mẫu dưới thì chọn mẫu đó; đổi bất kỳ thông số nào khác đi thì về Tuỳ chỉnh
    let dang = Some(SAN.iter().skip(1).position(|&(_, g, m, giu)| g == h.ghi_ra && m == h.mau && giu == h.giu_ten).map_or(0, |i| i + 1));
    // Đầu khối: cùng cao và cùng kiểu chữ với đầu Kết quả
    let (r, _) = ui.allocate_exact_size(vec2(rong, CAO_DAU_COT), Sense::hover());
    let dai = Rect::from_min_max(pos2(r.left() - LE_TRAI, r.top()), pos2(r.right() + LE_TRAI, r.bottom()));
    let (y, _) = dai_dau_cot(ui, dai, "Hay dùng");
    let p = ui.painter();
    let chu_dang = dang.map_or(SAN[0].0, |i| SAN[i].0);
    let g = rh::cat(p, chu_dang, rh::chu(11.5), if dang.is_some() { XANH } else { rh::CHU_PHU }, rong - 80.0, false);
    p.galley(pos2(dai.right() - LE_DAU_COT - g.size().x, y - g.size().y / 2.0), g, rh::CHU_PHU);
    // Danh sách mẫu: mỗi mẫu một dòng
    let ten_dich = ten_cuoi(ra);
    ui.add_space(8.0);
    for (i, &(ten, g, mau, giu)) in SAN.iter().enumerate() {
        let (o, ph) = ui.allocate_exact_size(vec2(rong, 38.0), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, dang == Some(i), ten));
        let chon = dang == Some(i);
        let p = ui.painter();
        if chon {
            p.rect(o, 8.0, rh::XANH_NHAT, Stroke::new(1.0, rgb(0xb3d1f0)), StrokeKind::Inside);
        } else if ph.hovered() {
            p.rect_filled(o, 8.0, rgb(0xf0f0f0));
        }
        let o_icon = Rect::from_min_size(pos2(o.left() + 6.0, o.center().y - 12.0), vec2(24.0, 24.0));
        p.rect_filled(o_icon, 6.0, if chon { Color32::WHITE } else { rgb(0xececec) });
        icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), vec2(14.0, 14.0)), ICON_SAN[i], Some(if chon { XANH } else { rh::CHU_VUA }), 1.6);
        let x = o_icon.right() + 8.0;
        let p = ui.painter();
        let g_ten = rh::cat(p, ten, rh::dam(11.5), if chon { XANH } else { rh::CHU }, o.right() - x - 8.0, false);
        let g_mo = rh::cat(p, &mo_ta_san(i, &ten_dich), rh::chu(10.5), rh::CHU_PHU, o.right() - x - 8.0, false);
        let cao = g_ten.size().y + 1.0 + g_mo.size().y;
        let y = o.center().y - cao / 2.0;
        p.galley(pos2(x, y + g_ten.size().y + 1.0), g_mo, rh::CHU_PHU);
        p.galley(pos2(x, y), g_ten, rh::CHU);
        if ph.on_hover_text(mo_ta_san(i, &ten_dich)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            // Tuỳ chỉnh: giữ nguyên thông số đang có nếu đã là tuỳ chỉnh; đang ở mẫu khác thì đặt bộ mặc định của nó
            if i > 0 || dang != Some(0) {
                (h.ghi_ra, h.mau, h.giu_ten) = (g, mau.into(), giu);
            }
        }
        ui.add_space(2.0);
    }
    // Đặt tên file
    ui.add_space(14.0);
    let (r, _) = ui.allocate_exact_size(vec2(rong, 16.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, "Đặt tên file", rh::dam(12.0), rh::CHU);
    let f = rh::chu(11.5);
    let x_o = ui.cursor().left();
    let rong_o = rong;
    // Mẫu tên + nút ▾ gợi ý (không nhãn riêng: tiêu đề "Đặt tên file" đã đủ nghĩa)
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(rong, 28.0), Sense::hover());
    let o_mau = Rect::from_min_size(pos2(x_o, r.top()), vec2(rong_o, 28.0));
    o_nhap(ui, o_mau, &mut h.mau, egui::FontId::monospace(11.5), true, "", 25.0, "Mẫu tên");
    ui.interact(o_mau.with_max_x(o_mau.right() - 30.0), ui.scope_id().with("dr_mau_goi_y"), Sense::hover()).on_hover_text("Mẫu tên file");
    let o_v = Rect::from_center_size(pos2(o_mau.right() - 17.0, o_mau.center().y), vec2(26.0, 26.0));
    let ph_v = ui.interact(o_v, ui.scope_id().with("dr_mo_mau"), Sense::click());
    ph_v.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Gợi ý mẫu tên"));
    if ph_v.hovered() {
        ui.painter().rect_filled(o_v, 6.0, rh::XAM);
    }
    icon_svg::ve_net(ui, Rect::from_center_size(o_v.center(), vec2(14.0, 14.0)), "chev_xuong", Some(rh::CHU_VUA), 2.0);
    if ph_v.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        h.mo_mau = !h.mo_mau;
    }
    let (vd_hs, vd_tm) = mau_vd.map_or(("4766".to_string(), "HOP 462".to_string()), |p| (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), dau_ra::ten_thu_muc(p)));
    if h.mo_mau {
        let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN_O)).corner_radius(8).inner_margin(4).shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(38) });
        let vung = egui::Area::new(ui.scope_id().with("dr_ds_mau")).order(egui::Order::Foreground).fixed_pos(pos2(o_mau.left(), o_mau.bottom() + 4.0)).show(ui.ctx(), |ui| {
            khung.show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for m in [M1, M2, M3] {
                    let vd = tach::ten_van_ban(&m.replace("{thumuc}", &vd_tm), &vd_hs, 1);
                    let vd = vd.strip_suffix(".pdf").unwrap_or(&vd).to_string();
                    let (r, ph) = ui.allocate_exact_size(vec2(rong_o - 10.0, 26.0), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, m));
                    if ph.hovered() {
                        ui.painter().rect_filled(r, 6.0, rh::XAM);
                    }
                    ui.painter().text(pos2(r.left() + 9.0, r.center().y), Align2::LEFT_CENTER, m, egui::FontId::monospace(11.0), rh::CHU);
                    let g = rh::cat(ui.painter(), &vd, rh::chu(11.0), rh::CHU_PHU, (r.width() / 2.0 - 10.0).max(20.0), false);
                    ui.painter().galley(pos2(r.right() - 9.0 - g.size().x, r.center().y - g.size().y / 2.0), g, rh::CHU_PHU);
                    if ph.clicked() {
                        h.mau = m.into();
                        h.mo_mau = false;
                    }
                }
            });
        });
        let o = vung.response.rect;
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.press_origin().is_some_and(|p| !o.contains(p) && !o_v.contains(p))) {
            h.mo_mau = false;
        }
    }
    // Chip biến: tên = làm nổi trong Kết quả, + = chèn vào mẫu
    ui.add_space(6.0);
    const CAO_CHIP: f32 = 18.0;
    let chip = [("{hoso}", Sang::HoSo, format!("Tên hồ sơ: {vd_hs}")), ("{n}", Sang::VanBan, "Số văn bản: 1".to_string()), ("{n7}", Sang::VanBan, "Số 7 chữ số: 0000001".to_string()), ("{thumuc}", Sang::Hop, format!("Tên hộp: {vd_tm}"))];
    let f_chip = egui::FontId::monospace(10.5);
    let mut xep: Vec<(usize, Rect, Arc<egui::Galley>, Arc<egui::Galley>)> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for (i, (ten, _, _)) in chip.iter().enumerate() {
        let g = ui.painter().layout_no_wrap(ten.to_string(), f_chip.clone(), rh::CHU_VUA);
        let g_c = ui.painter().layout_no_wrap("+".into(), rh::dam(11.0), XANH);
        let w = 8.0 + g.size().x + 4.0 + 1.0 + 6.0 + g_c.size().x + 6.0;
        // Chip xếp từ mép trái cột (không thụt theo cột nhãn) để 4 chip vừa một hàng
        if x > 0.0 && x + w > rong {
            (x, y) = (0.0, y + CAO_CHIP + 4.0);
        }
        xep.push((i, Rect::from_min_size(pos2(x, y), vec2(w, CAO_CHIP)), g, g_c));
        x += w + 4.0;
    }
    let (r, _) = ui.allocate_exact_size(vec2(rong, y + CAO_CHIP), Sense::hover());
    for (i, o, g, g_c) in xep {
        let o = o.translate(vec2(r.left(), r.top()));
        let (ten, loai, nghia) = &chip[i];
        let bat = h.sang == Some(*loai);
        let (nen, vien, mau) = if bat { (NEN_SANG, VIEN_SANG, rh::CHU) } else { (rgb(0xececec), rgb(0xececec), rh::CHU_VUA) };
        let p = ui.painter();
        p.rect(o, CAO_CHIP / 2.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        let o_ten = Rect::from_min_max(o.min, pos2(o.left() + 12.0 + g.size().x, o.bottom()));
        let o_cong = Rect::from_min_max(pos2(o_ten.right(), o.top()), o.max);
        p.vline(o_cong.left() + 0.5, o.y_range().shrink(4.0), Stroke::new(1.0, Color32::from_black_alpha(18)));
        let g = if bat { ui.painter().layout_no_wrap(ten.to_string(), egui::FontId::monospace(10.5), mau) } else { g };
        ui.painter().galley(pos2(o.left() + 8.0, o.center().y - g.size().y / 2.0), g, mau);
        ui.painter().galley(pos2(o_cong.center().x - g_c.size().x / 2.0, o.center().y - g_c.size().y / 2.0), g_c, XANH);
        let ph = ui.interact(o_ten, ui.scope_id().with(("dr_chip", i)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, bat, *ten));
        if ph.on_hover_text(format!("{nghia} · bấm để xem trong Kết quả")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            h.sang = if bat { None } else { Some(*loai) };
        }
        let ph = ui.interact(o_cong, ui.scope_id().with(("dr_chen", i)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Chèn vào mẫu"));
        if ph.on_hover_text("Chèn vào mẫu tên").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            h.mau.push_str(ten);
        }
    }
    // Số bắt đầu
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(vec2(rong, 28.0), Sense::hover());
    let g_sb = ui.painter().layout_no_wrap("Số bắt đầu".into(), f.clone(), rh::CHU_VUA);
    let x_so = r.left() + g_sb.size().x + 10.0;
    ui.painter().galley(pos2(r.left(), r.center().y - g_sb.size().y / 2.0), g_sb, rh::CHU_VUA);
    let o_so = Rect::from_min_size(pos2(x_so, r.top()), vec2(68.0, 28.0));
    if o_nhap(ui, o_so, &mut h.bat_dau, f.clone(), true, "", 0.0, "Số bắt đầu").changed() {
        h.bat_dau.retain(|c| c.is_ascii_digit());
        h.bat_dau.truncate(6);
    }
    // Hồ sơ 1 văn bản giữ tên gốc
    let chu = "Hồ sơ 1 văn bản giữ tên gốc";
    let g = ui.painter().layout_no_wrap(chu.into(), f.clone(), rh::CHU);
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(vec2(rong, 20.0), Sense::hover());
    let o = Rect::from_min_size(pos2(x_o, r.top()), vec2(16.0 + 7.0 + g.size().x, 20.0));
    let ph = ui.interact(o, ui.scope_id().with("dr_giu_ten"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, h.giu_ten, chu));
    let o_tick = Rect::from_min_size(pos2(o.left(), o.center().y - 8.0), vec2(16.0, 16.0));
    let p = ui.painter();
    if h.giu_ten {
        p.rect_filled(o_tick, 3.0, XANH);
        icon_svg::ve_net(ui, o_tick.shrink(2.0), "rh_tick", Some(Color32::WHITE), 2.5);
    } else {
        p.rect(o_tick, 3.0, Color32::WHITE, Stroke::new(1.0, if ph.hovered() { XANH } else { rgb(0x767676) }), StrokeKind::Inside);
    }
    ui.painter().galley(pos2(o_tick.right() + 7.0, o.center().y - g.size().y / 2.0), g, rh::CHU);
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        h.giu_ten = !h.giu_ten;
        // Bỏ giữ tên ở kiểu Ghi đè = chỉ còn ghi cạnh gốc
        if !h.giu_ten && h.ghi_ra == GhiRa::GhiDe {
            h.ghi_ra = GhiRa::CanhGoc;
        }
    }
}

/// Cột phải: chip số file / thư mục mới / cần xem, đổi kiểu xem, cảnh báo + nút sửa nhanh, danh sách.
fn ket_qua(ui: &mut egui::Ui, h: &mut HopDauRa, kh: &KeHoach, cay: &[Dong], gon: &[DongGon], cao_than: f32) {
    let rong = ui.available_width();
    let dinh = ui.cursor().top();
    // Đầu Kết quả: cùng kiểu dải với "Hay dùng"; số liệu dạng chữ, "Cần xem" và "Rút gọn / Đầy đủ" là link lọc / đổi kiểu
    let (r, _) = ui.allocate_exact_size(vec2(rong, CAO_DAU_COT), Sense::hover());
    let (y, phai_td) = dai_dau_cot(ui, r, "Kết quả");
    let f_so = rh::chu(11.5);
    let giua = |g: &egui::Galley| y - g.size().y / 2.0;
    // Ngay sau tiêu đề: số chỗ cần xem (đỏ khi > 0), rồi số file / thư mục mới
    let so_loi = kh.ho_so_loi.len();
    let mut x = phai_td + 10.0;
    let g = ui.painter().layout_no_wrap(format!("{so_loi} cần xem"), rh::dam(11.5), if so_loi > 0 { rh::DO } else { rh::CHU_MO });
    ui.painter().galley(pos2(x, giua(&g)), g.clone(), rh::CHU);
    x += g.size().x;
    let g = ui.painter().layout_no_wrap(format!(" · {} file · {} thư mục mới", kh.so_file, kh.thu_muc_moi.len()), f_so.clone(), rh::CHU_PHU);
    ui.painter().galley(pos2(x, giua(&g)), g, rh::CHU_PHU);
    // Bên phải: [Trạng thái ▾] · Rút gọn / Đầy đủ
    let chu_xem = if h.rut_gon { "Đầy đủ" } else { "Rút gọn" };
    let g_xem = ui.painter().layout_no_wrap(chu_xem.into(), f_so.clone(), XANH);
    let goc_xem = pos2(r.right() - LE_DAU_COT - g_xem.size().x, giua(&g_xem));
    if rh::link(ui, goc_xem, ui.scope_id().with("dr_kieu_xem"), chu_xem, f_so.clone()).on_hover_text("Đổi kiểu xem").clicked() {
        h.rut_gon = !h.rut_gon;
    }
    let g_cham = ui.painter().layout_no_wrap("·".into(), f_so.clone(), rh::CHU_MO);
    let x_cham = goc_xem.x - 8.0 - g_cham.size().x;
    ui.painter().galley(pos2(x_cham, giua(&g_cham)), g_cham, rh::CHU_MO);
    o_loc_trang_thai(ui, x_cham - 8.0, y, &mut h.loc, kh);
    // Cảnh báo (còn lỗi thì nút Tách ở thanh dưới bị khoá)
    let mut canh_bao: Vec<(String, Option<(String, &str)>)> = Vec::new();
    if kh.thieu_n {
        let vd = kh.ho_so.first().map_or("4766".to_string(), |x| x.pdf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
        canh_bao.push(("Mẫu tên cần có {n} để các văn bản của một hồ sơ không trùng tên.".into(), Some((format!("Dùng {vd}.1"), M1))));
    }
    if kh.so_trung > 0 {
        let chu = match &kh.ten_trung {
            Some(t) => format!("{} file trùng tên vì có hồ sơ cùng tên {t} ở hai hộp khác nhau.", kh.so_trung),
            None => format!("{} file trùng tên.", kh.so_trung),
        };
        canh_bao.push((chu, (!h.mau.contains("{thumuc}")).then_some(("Dùng tên kèm hộp".to_string(), M3))));
    }
    if let Some(e) = &kh.loi_dich {
        let chu = if e.contains("nằm trong thư mục nguồn") { "Thư mục lưu nằm trong thư mục nguồn: lần quét sau sẽ lẫn kết quả.".to_string() } else { e.clone() };
        canh_bao.push((chu, None));
    }
    for (k, (chu, sua)) in canh_bao.iter().enumerate() {
        ui.add_space(10.0);
        let rong_hop = rong - 32.0;
        let f_sua = rh::chu(11.5);
        let rong_sua = sua.as_ref().map_or(0.0, |(n, _)| ui.painter().layout_no_wrap(n.clone(), f_sua.clone(), XANH).size().x + 12.0);
        let g = ui.painter().layout(chu.clone(), rh::chu(11.5), rgb(0x7d1007), rong_hop - 24.0 - rong_sua);
        let cao = g.size().y + 14.0;
        let (o, _) = ui.allocate_exact_size(vec2(rong, cao), Sense::hover());
        let o = Rect::from_min_size(pos2(o.left() + 16.0, o.top()), vec2(rong_hop, cao));
        ui.painter().rect(o, 8.0, rgb(0xfaeae8), Stroke::new(1.0, rgb(0xf0b4ae)), StrokeKind::Inside);
        ui.painter().galley(pos2(o.left() + 12.0, o.center().y - g.size().y / 2.0), g, rgb(0x7d1007));
        if let Some((nhan, mau)) = sua {
            let g_n = ui.painter().layout_no_wrap(nhan.clone(), f_sua.clone(), rh::DO);
            let goc = pos2(o.right() - 12.0 - g_n.size().x, o.center().y - g_n.size().y / 2.0);
            if link_mau(ui, goc, ui.scope_id().with(("dr_sua", k)), nhan, f_sua, rh::DO).clicked() {
                h.mau = mau.to_string();
            }
        }
    }
    // Tiêu đề cột + danh sách
    let (r, _) = ui.allocate_exact_size(vec2(rong, 28.0), Sense::hover());
    let x0 = r.left() + 28.0;
    let iw = rong - 56.0;
    let f_cot = rh::dam(11.0);
    let p = ui.painter();
    let yc = r.top() + 8.0 + 7.0;
    if h.rut_gon {
        let c = (iw - 124.0 - 20.0) / 2.3;
        for (chu, xx) in [("Hồ sơ gốc", x0), ("File tạo ra", x0 + c + 10.0), ("Trạng thái", x0 + c * 2.3 + 20.0)] {
            p.text(pos2(xx, yc), Align2::LEFT_CENTER, chu, f_cot.clone(), rh::CHU_PHU);
        }
    } else {
        let c = (iw - 24.0 - 124.0 - 24.0) / 2.2;
        for (chu, xx) in [("Gốc · đang mở", x0), ("Đích · sau khi tách", x0 + c + 8.0 + 24.0 + 8.0), ("Trạng thái", x0 + c * 2.2 + 24.0 + 24.0)] {
            p.text(pos2(xx, yc), Align2::LEFT_CENTER, chu, f_cot.clone(), rh::CHU_PHU);
        }
    }
    let (o, _) = ui.allocate_exact_size(vec2(rong, 0.0), Sense::hover());
    // Danh sách lấp phần còn lại của thân (cảnh báo nhiều thì danh sách ngắn lại, thân không đổi)
    let cao_list = (cao_than - (o.top() - dinh) - 16.0 - 4.0).max(60.0);
    let mut khung = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(o.left() + 16.0, o.top()), vec2(rong - 32.0, cao_list + 4.0))));
    // Viền vẽ sau cùng, đè lên nền dòng, để 4 góc bo không bị nền dòng che mất nét
    let ph = egui::Frame::new().inner_margin(2).show(&mut khung, |ui| {
        ui.set_width(rong - 36.0);
        let n = if h.rut_gon { gon.len() } else { cay.len() };
        if n == 0 {
            let (r, _) = ui.allocate_exact_size(vec2(rong - 36.0, cao_list), Sense::hover());
            let chu = if h.loc.is_some() { "Không có file nào ở trạng thái này" } else { "Phân tích thư mục để xem trước kết quả" };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, chu, rh::chu(12.0), rh::CHU_MO);
            return;
        }
        egui::ScrollArea::vertical().id_salt("dr_ds").min_scrolled_height(cao_list).max_height(cao_list).auto_shrink([false, false]).show_rows(ui, CAO_DONG, n, |ui, khoang| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for i in khoang {
                let (o, _) = ui.allocate_exact_size(vec2(ui.available_width(), CAO_DONG), Sense::hover());
                let p = ui.painter();
                let y = o.center().y;
                let (x0, iw) = (o.left() + 12.0, o.width() - 24.0);
                if h.rut_gon {
                    let d = &gon[i];
                    if let Some(c) = d.nen {
                        p.rect_filled(o, 0.0, c);
                    }
                    let c = (iw - 124.0 - 20.0) / 2.3;
                    let noi = |s: Sang| (h.sang == Some(s)).then_some(NEN_SANG);
                    let mau_noi = |s: Sang, m: Color32| if h.sang == Some(s) { rh::CHU } else { m };
                    let g = chu_doan(p, &[(&d.goc, rh::chu(11.5), mau_noi(Sang::HoSo, rh::CHU_PHU), noi(Sang::HoSo))], c);
                    p.galley(pos2(x0, y - g.size().y / 2.0), g, rh::CHU_PHU);
                    let g = chu_doan(p, &[(&d.thu_muc, rh::chu(11.5), mau_noi(Sang::Hop, rh::CHU_PHU), noi(Sang::Hop)), (&d.ten, rh::dam(11.5), rh::CHU, noi(Sang::VanBan))], c * 1.3);
                    p.galley(pos2(x0 + c + 10.0, y - g.size().y / 2.0), g, rh::CHU);
                    ve_nhan(p, x0 + c * 2.3 + 20.0, y, d.nhan, d.kieu);
                } else {
                    let d = &cay[i];
                    if d.sang.is_some() && d.sang == h.sang {
                        p.rect_filled(o, 0.0, NEN_SANG);
                        p.rect_filled(Rect::from_min_size(o.min, vec2(3.0, o.height())), 0.0, VIEN_SANG);
                    } else if let Some(c) = d.nen {
                        p.rect_filled(o, 0.0, c);
                    }
                    let c = (iw - 24.0 - 124.0 - 24.0) / 2.2;
                    ve_nhanh(p, &d.l, d.nhanh[0], x0, o.top(), o.bottom());
                    ve_nhanh(p, &d.r, d.nhanh[1], x0 + c + 8.0 + 24.0 + 8.0, o.top(), o.bottom());
                    ve_o(p, &d.l, x0, y, c);
                    if d.mui {
                        p.text(pos2(x0 + c + 8.0 + 12.0, y), Align2::CENTER_CENTER, "→", rh::chu(12.0), rh::CHU_MO);
                    }
                    ve_o(p, &d.r, x0 + c + 8.0 + 24.0 + 8.0, y, c * 1.2);
                    if let Some((chu, kieu)) = &d.nhan {
                        ve_nhan(p, x0 + c * 2.2 + 24.0 + 24.0, y, chu, *kieu);
                    }
                }
                // Kẻ dòng chỉ ở Rút gọn; Đầy đủ để đường cây liền mạch
                if h.rut_gon && i + 1 < n {
                    p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, KE_DONG));
                }
            }
        });
    });
    khung.painter().rect_stroke(ph.response.rect, 6.0, Stroke::new(1.0, rh::VIEN_NHAT), StrokeKind::Inside);
    ui.allocate_exact_size(vec2(rong, ph.response.rect.height() + 16.0), Sense::hover());
}

/// Ô lọc "Trạng thái ▾" dạng link, mép phải tại `phai`, căn giữa `y`: Tất cả + các trạng thái kèm số file.
fn o_loc_trang_thai(ui: &mut egui::Ui, phai: f32, y: f32, loc: &mut Option<TrangThai>, kh: &KeHoach) {
    let f = rh::chu(11.5);
    let chu = loc.map_or("Trạng thái".to_string(), |t| format!("Trạng thái: {}", t.chu()));
    let g = ui.painter().layout_no_wrap(chu.clone(), f.clone(), XANH);
    let o = Rect::from_min_size(pos2(phai - 14.0 - g.size().x, y - g.size().y / 2.0), vec2(g.size().x + 14.0, g.size().y));
    let ph = ui.interact(o.expand(3.0), ui.scope_id().with("dr_loc_tt"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Trạng thái"));
    ui.painter().galley(o.min, g, XANH);
    icon_svg::ve_net(ui, Rect::from_center_size(pos2(o.right() - 5.0, y), vec2(9.0, 9.0)), "chev_xuong", Some(XANH), 2.2);
    if ph.hovered() {
        ui.painter().hline(o.left()..=o.right() - 12.0, o.bottom(), Stroke::new(1.0, XANH));
    }
    let ph = ph.on_hover_text("Lọc danh sách theo trạng thái").on_hover_cursor(egui::CursorIcon::PointingHand);
    let dem = |t: TrangThai| kh.file.iter().filter(|f| f.trang_thai == t).count();
    let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN_O)).corner_radius(8).inner_margin(4).shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(38) });
    egui::Popup::menu(&ph).width(170.0).frame(khung).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let muc = std::iter::once((None, "Tất cả".to_string(), kh.file.len())).chain(TrangThai::TAT_CA.iter().map(|&t| (Some(t), t.chu().to_string(), dem(t))));
        for (gt, ten, so) in muc {
            let (r, ph) = ui.allocate_exact_size(vec2(162.0, 26.0), Sense::click());
            let chon = gt == *loc;
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, &ten));
            let nen = if chon { rh::XANH_NHAT } else if ph.hovered() { rh::XAM } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(r, 6.0, nen);
            let mau = if so == 0 && gt.is_some() { rh::CHU_MO } else { rh::CHU };
            ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, &ten, rh::chu(12.0), mau);
            ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, so.to_string(), rh::chu(11.5), rh::CHU_PHU);
            if ph.clicked() {
                *loc = gt;
                ui.close();
            }
        }
    });
}

/// Link chữ có màu tuỳ chọn (gạch chân khi rê chuột).
fn link_mau(ui: &mut egui::Ui, goc: egui::Pos2, id: egui::Id, chu: &str, f: egui::FontId, mau: Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(chu.into(), f, mau);
    let o = Rect::from_min_size(goc, g.size());
    let ph = ui.interact(o.expand(2.0), id, Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu));
    ui.painter().galley(goc, g, mau);
    if ph.hovered() {
        ui.painter().hline(o.x_range(), o.bottom(), Stroke::new(1.0, mau));
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}
