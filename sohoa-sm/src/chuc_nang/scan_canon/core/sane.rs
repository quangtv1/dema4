//! Backend SANE qua chương trình `scanimage` có sẵn trên máy (macOS, Linux): không nhúng, không link thư viện SANE.
//!
//! Tên tuỳ chọn theo trang man `scanimage(1)` và `sane-canon_dr(5)`; tuỳ chọn nào máy không có thì bỏ (hỏi bằng
//! `scanimage -d <máy> --help`). Con thực sự chạy là một đoạn `sh` bọc `scanimage`: đọc `dung` trên stdin rồi gửi
//! `SIGTERM` (scanimage xử lý như `SIGINT`: huỷ lượt quét êm, giữ trang đã ghi; dùng `SIGTERM` vì tiến trình nền
//! của `sh` bỏ qua `SIGINT` từ lúc khởi tạo). Stdin đóng (app mất) cũng dừng quét, nên không còn `scanimage`
//! mồ côi giữ máy.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use super::may_quet::{chay_gom_dong, so_tu_ten_tep, CauHinhQuet, KhoGiay, LenhCon, LoiQuet, Mat, MatTrang, MayQuet, Mau, SuKienQuet, ThietBi};

/// Máy quét qua SANE dùng được trên hệ điều hành này không (cần `scanimage`, kiểm ở `liet_ke`).
pub fn ho_tro() -> bool {
    cfg!(unix)
}

const HAN_LIET_KE: Duration = Duration::from_secs(30);
const HAN_HOI_KHA_NANG: Duration = Duration::from_secs(20);
const HAN_KIEM_TRA: Duration = Duration::from_secs(20);

/// Đầu ra `scanimage -d <máy> -A`: máy mở được thì in danh sách tuỳ chọn; mở không được thì stdout trống (lỗi ở stderr).
fn ket_qua_kiem_tra(dong: &[String]) -> Result<(), LoiQuet> {
    if dong.iter().any(|d| d.contains("All options") || d.trim_start().starts_with("--")) { Ok(()) } else { Err(LoiQuet::KhongThayMay) }
}

/// Nơi tìm `scanimage` trước `PATH` (app mở từ Finder không có `PATH` của shell).
const THU_MUC_UNG_VIEN: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

fn chay_duoc(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// Tìm `scanimage` trong các thư mục ứng viên rồi tới các thư mục của `path_env`.
pub fn tim_trong(ung_vien: &[PathBuf], path_env: Option<OsString>) -> Option<PathBuf> {
    let tu_path = path_env.map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    ung_vien.iter().chain(tu_path.iter()).map(|d| d.join("scanimage")).find(|p| chay_duoc(p))
}

pub fn tim_scanimage() -> Option<PathBuf> {
    if !ho_tro() {
        return None;
    }
    let ung_vien: Vec<PathBuf> = THU_MUC_UNG_VIEN.iter().map(PathBuf::from).collect();
    tim_trong(&ung_vien, std::env::var_os("PATH"))
}

/// Các tuỳ chọn máy báo trong `scanimage -d <máy> --help`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KhaNang {
    /// Đã đọc được danh sách tuỳ chọn thật của máy. Chưa đọc được thì chỉ dùng nhóm tuỳ chọn cốt lõi.
    pub da_do: bool,
    pub tuy_chon: HashSet<String>,
    /// Giá trị của `--source`.
    pub nguon: Vec<String>,
    /// Vùng quét lớn nhất (mm) theo khoảng giá trị của `--page-width` / `--page-height` (hoặc `-x` / `-y`).
    pub rong_toi_da_mm: Option<f32>,
    pub cao_toi_da_mm: Option<f32>,
}

impl KhaNang {
    /// Tuỳ chọn tuỳ chọn (không cốt lõi) chỉ dùng khi máy báo có.
    pub fn co(&self, ten: &str) -> bool {
        self.da_do && self.tuy_chon.contains(ten)
    }

    fn co_nguon(&self, ten: &str) -> bool {
        !self.da_do || self.nguon.is_empty() || self.nguon.iter().any(|n| n == ten)
    }

    /// Khổ giấy lớn nhất (rộng, cao) mm khi máy báo đủ cả hai chiều.
    pub fn kho_toi_da(&self) -> Option<(f32, f32)> {
        Some((self.rong_toi_da_mm?, self.cao_toi_da_mm?))
    }

    /// Máy báo rõ có / không có nguồn "ADF Duplex"; chưa đọc được danh sách nguồn thì `None`.
    fn hai_mat(&self) -> Option<bool> {
        (self.da_do && !self.nguon.is_empty()).then(|| self.nguon.iter().any(|n| n == "ADF Duplex"))
    }
}

/// Cận trên của khoảng "0..219.428mm (in steps of ...)" → 219.428. Không phải khoảng mm thì `None`.
fn toi_da_mm(sau: &str) -> Option<f32> {
    let (_, p) = sau.split_once("..")?;
    let so: String = p.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    p[so.len()..].starts_with("mm").then(|| so.parse().ok()).flatten()
}

/// Đầu ra `scanimage --help` của một máy → khả năng.
pub fn kha_nang_tu_help(help: &str) -> KhaNang {
    let mut kn = KhaNang::default();
    for dong in help.lines() {
        let t = dong.trim_start();
        // Tuỳ chọn ngắn "-l 0..219.4mm [0]" (vùng quét): chỉ cần biết có và giới hạn
        if let Some(sau) = t.strip_prefix('-').filter(|x| !x.starts_with('-')) {
            let ten: String = sau.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            if ten.len() == 1 {
                match ten.as_str() {
                    "x" => kn.rong_toi_da_mm = kn.rong_toi_da_mm.or_else(|| toi_da_mm(&sau[1..])),
                    "y" => kn.cao_toi_da_mm = kn.cao_toi_da_mm.or_else(|| toi_da_mm(&sau[1..])),
                    _ => {}
                }
                kn.tuy_chon.insert(ten);
            }
            continue;
        }
        let Some(sau) = t.strip_prefix("--") else { continue };
        let ten: String = sau.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if ten.is_empty() {
            continue;
        }
        match ten.as_str() {
            "source" => {
                // "--source ADF Front|ADF Back|ADF Duplex [ADF Front]"
                let gia_tri = sau[ten.len()..].trim();
                let gia_tri = gia_tri.rsplit_once(" [").map_or(gia_tri, |(truoc, _)| truoc);
                kn.nguon = gia_tri.split('|').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
            }
            "page-width" => kn.rong_toi_da_mm = toi_da_mm(&sau[ten.len()..]),
            "page-height" => kn.cao_toi_da_mm = toi_da_mm(&sau[ten.len()..]),
            _ => {}
        }
        kn.tuy_chon.insert(ten);
    }
    kn.da_do = kn.tuy_chon.contains("resolution") || kn.tuy_chon.contains("source");
    kn
}

/// Tự động phát hiện khổ: hồ sơ bật tự cắt, khổ giấy tự động và máy có `--swcrop`.
fn che_do_tu_dong(ch: &CauHinhQuet, kn: &KhaNang) -> bool {
    ch.kho_giay == KhoGiay::TuDong && ch.tu_kho && kn.co("swcrop")
}

fn co_chu(b: bool) -> &'static str {
    if b {
        "yes"
    } else {
        "no"
    }
}

/// Đối số `scanimage` cho một lần nạp giấy. `scanimage` chỉ ghi JPEG với chất lượng cố định 75, nên ảnh được ghi PNG
/// (không mất dữ liệu) `p%06d.png` đánh số từ `so_dau` rồi `doc_dong` nén lại thành `p%06d.jpg` đúng chất lượng của
/// hồ sơ. Mỗi trang xong `scanimage` in đường dẫn file ra stdout (`--batch-print`).
pub fn doi_so(tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32, kn: &KhaNang) -> Vec<OsString> {
    let mut a: Vec<OsString> = Vec::new();
    let mut them = |s: &str| a.push(OsString::from(s));
    them("-d");
    them(&tb.ma);
    // Nhóm cốt lõi: backend nào cũng có
    let nguon = if ch.mat == Mat::HaiMat && kn.co_nguon("ADF Duplex") { "ADF Duplex" } else { "ADF Front" };
    them("--source");
    them(nguon);
    them("--mode");
    them(if ch.mau == Mau::Mau { "Color" } else { "Gray" });
    them("--resolution");
    them(&ch.dpi.to_string());
    // Nhóm tuỳ chọn của canon_dr: chỉ khi máy báo có
    if kn.co("swdeskew") {
        them(&format!("--swdeskew={}", co_chu(ch.nghieng)));
    }
    if ch.nghieng && kn.co("rollerdeskew") {
        them("--rollerdeskew=yes");
    }
    let tu_dong = che_do_tu_dong(ch, kn);
    if kn.co("swcrop") {
        them(&format!("--swcrop={}", co_chu(tu_dong)));
    }
    // Khổ cố định: đúng khổ đã chọn (không chọn mà tắt tự cắt thì lấy A4). Tự động: lấy vùng lớn nhất máy cho phép
    // rồi swcrop cắt theo mép giấy, nên tờ dài hơn khổ mặc định (Letter) của backend không bị cắt cụt.
    let kich = if tu_dong { kn.kho_toi_da() } else { ch.kho_giay.mm().or(Some((210.0, 297.0))).map(|(r, c)| (kn.rong_toi_da_mm.map_or(r, |m| r.min(m)), kn.cao_toi_da_mm.map_or(c, |m| c.min(m)))) };
    if let (Some((r, c)), true) = (kich, kn.co("page-width") && kn.co("page-height")) {
        for s in ["--page-width", &r.to_string(), "--page-height", &c.to_string()] {
            them(s);
        }
        if ["l", "t", "x", "y"].iter().all(|o| kn.co(o)) {
            for s in ["-l", "0", "-t", "0", "-x", &r.to_string(), "-y", &c.to_string()] {
                them(s);
            }
        }
    }
    // Luôn để app tự dò trang trắng (người dùng duyệt), không để backend bỏ ngầm
    if kn.co("swskip") {
        them("--swskip=0");
    }
    if ch.trung_nap && kn.co("df-action") {
        them("--df-action=Stop");
    }
    them("--format=png");
    them("--batch-print");
    them(&format!("--batch-start={so_dau}"));
    // Dấu % trong đường dẫn phải nhân đôi vì `--batch` là mẫu kiểu printf
    let mau = format!("{}/p%06d.png", thu_muc.to_string_lossy().trim_end_matches('/').replace('%', "%%"));
    a.push(OsString::from(format!("--batch={mau}")));
    a
}

/// Dòng `scanimage -L`: "device `canon_dr:libusb:001:004' is a CANON DR-G1130 sheetfed scanner".
/// Chỉ giữ máy của backend `canon_dr`.
pub fn thiet_bi_tu_dau_ra(dau_ra: &str) -> Vec<ThietBi> {
    dau_ra
        .lines()
        .filter_map(|dong| {
            let sau = dong.trim().strip_prefix("device ")?;
            let sau = sau.trim_start_matches(['`', '\'']);
            let (ma, phan_sau) = sau.split_once('\'')?;
            if !ma.starts_with("canon_dr:") {
                return None;
            }
            let ten = phan_sau.trim().strip_prefix("is a").unwrap_or(phan_sau).trim();
            Some(ThietBi { ma: ma.to_string(), ten: if ten.is_empty() { ma.to_string() } else { ten.to_string() } })
        })
        .collect()
}

/// Mã thoát + stderr của `scanimage` → lỗi người dùng đọc được. Chữ theo bảng trạng thái chuẩn của SANE; chuỗi lạ → `Khac` kèm nguyên văn.
pub fn loi_tu_thoat(_ma: Option<i32>, stderr: &str) -> LoiQuet {
    let e = stderr.to_lowercase();
    if e.contains("out of documents") {
        LoiQuet::HetGiay
    } else if e.contains("jammed") {
        LoiQuet::KetGiay
    } else if e.contains("error during device i/o") || e.contains("no scanners were identified") || e.contains("no such device") {
        LoiQuet::MatKetNoi
    } else if e.contains("device busy") {
        LoiQuet::Khac("Máy quét đang bận hoặc đang được chương trình khác dùng.".into())
    } else if e.contains("access to resource has been denied") {
        LoiQuet::Khac("Không có quyền dùng máy quét. Thử cắm lại cáp USB.".into())
    } else if e.contains("cover is open") {
        LoiQuet::Khac("Nắp máy quét đang mở.".into())
    } else if stderr.trim().is_empty() {
        LoiQuet::MatKetNoi
    } else {
        LoiQuet::Khac(stderr.trim().to_string())
    }
}

/// Số thứ tự trong tên file `p%06d.png` do `scanimage` ghi.
fn so_tu_ten_png(ten: &str) -> Option<u32> {
    so_tu_ten_tep(&format!("{}.jpg", ten.strip_suffix(".png")?))
}

/// Khổ giấy chuẩn (rộng × cao mm) để làm tròn kích thước ảnh sau khi cắt theo mép: A5, A4, Letter, Legal, A3.
const KHO_CHUAN_MM: [(f32, f32); 5] = [(148.0, 210.0), (210.0, 297.0), (215.9, 279.4), (215.9, 355.6), (297.0, 420.0)];
/// Sai lệch tương đối tối đa (mỗi chiều) để coi là cùng khổ chuẩn.
const SAI_LECH_KHO: f32 = 0.04;

/// Kích thước ảnh (px) sau khi cắt theo mép → kích thước px của khổ chuẩn gần nhất nếu lệch không quá 4% ở cả hai chiều
/// (xét cả tờ nằm ngang); không gần khổ nào thì `None`. `cho_a3`: máy quét được A3.
pub fn lam_tron_kho(rong_px: u32, cao_px: u32, dpi: u32, cho_a3: bool) -> Option<(u32, u32)> {
    if dpi == 0 || rong_px == 0 || cao_px == 0 {
        return None;
    }
    let mm = |px: u32| px as f32 / dpi as f32 * 25.4;
    let (r, c) = (mm(rong_px), mm(cao_px));
    let px = |v: f32| (v / 25.4 * dpi as f32).round() as u32;
    let mut tot: Option<(f32, (u32, u32))> = None;
    for (i, (sr, sc)) in KHO_CHUAN_MM.iter().enumerate() {
        if i == KHO_CHUAN_MM.len() - 1 && !cho_a3 {
            continue;
        }
        for (kr, kc) in [(*sr, *sc), (*sc, *sr)] {
            let lech = ((r - kr) / kr).abs().max(((c - kc) / kc).abs());
            if lech <= SAI_LECH_KHO && tot.is_none_or(|(l, _)| lech < l) {
                tot = Some((lech, (px(kr), px(kc))));
            }
        }
    }
    tot.map(|(_, kich)| kich)
}

/// Đưa ảnh về đúng kích thước khổ chuẩn gần nhất (nếu có): thừa thì cắt, thiếu thì đệm trắng, đều ở giữa.
fn dua_ve_kho_chuan(anh: image::DynamicImage, dpi: u32, cho_a3: bool) -> image::DynamicImage {
    let Some((r, c)) = lam_tron_kho(anh.width(), anh.height(), dpi, cho_a3) else { return anh };
    if (r, c) == (anh.width(), anh.height()) {
        return anh;
    }
    let xam = !anh.color().has_color();
    let mut nen = image::RgbImage::from_pixel(r, c, image::Rgb([255, 255, 255]));
    let (dx, dy) = ((i64::from(r) - i64::from(anh.width())) / 2, (i64::from(c) - i64::from(anh.height())) / 2);
    image::imageops::overlay(&mut nen, &anh.to_rgb8(), dx, dy);
    let ra = image::DynamicImage::ImageRgb8(nen);
    if xam { image::DynamicImage::ImageLuma8(ra.into_luma8()) } else { ra }
}

/// Nén PNG của một trang thành `p%06d.jpg` cùng thư mục với `chat_luong` (ghi file tạm rồi đổi tên), xoá PNG.
/// `lam_tron = Some(cho_a3)` thì đưa kích thước về khổ chuẩn gần nhất. Trả về (đường dẫn JPEG, rộng, cao). PNG chưa đọc được (đang ghi dở / hỏng) → lỗi.
fn png_sang_jpeg(png: &Path, chat_luong: u8, dpi: u32, lam_tron: Option<bool>) -> Result<(PathBuf, u32, u32), String> {
    use jpeg_encoder::{ColorType, Encoder, PixelDensity};
    let anh = image::ImageReader::open(png).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string())?;
    let anh = match lam_tron {
        Some(cho_a3) => dua_ve_kho_chuan(anh, dpi, cho_a3),
        None => anh,
    };
    let (rong, cao) = (anh.width(), anh.height());
    let (r16, c16) = (u16::try_from(rong).map_err(|_| "ảnh quá lớn")?, u16::try_from(cao).map_err(|_| "ảnh quá lớn")?);
    let mut ra = Vec::new();
    let mut bm = Encoder::new(&mut ra, chat_luong.clamp(1, 100));
    let d = u16::try_from(dpi).unwrap_or(300);
    bm.set_density(PixelDensity::dpi(d));
    if anh.color().has_color() {
        bm.encode(anh.to_rgb8().as_raw(), r16, c16, ColorType::Rgb)
    } else {
        bm.encode(anh.to_luma8().as_raw(), r16, c16, ColorType::Luma)
    }
    .map_err(|e| e.to_string())?;
    let jpg = png.with_extension("jpg");
    let tam = png.with_extension("jpg.tmp");
    std::fs::write(&tam, &ra).map_err(|e| e.to_string())?;
    std::fs::rename(&tam, &jpg).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(png);
    Ok((jpg, rong, cao))
}

/// Đoạn `sh` bọc `scanimage` (`$@`): dừng êm khi nhận một dòng stdin hoặc stdin đóng. Mã thoát là của `scanimage`.
const DOAN_SH: &str = r#"exec 3<&0
"$@" &
pid=$!
( read -r _ <&3; kill -TERM "$pid" 2>/dev/null ) &
canh=$!
wait "$pid"
ma=$?
kill "$canh" 2>/dev/null
exit "$ma"
"#;

/// Trạng thái lượt quét hiện tại để đổi dòng tên file thành mặt trước / sau.
#[derive(Default)]
struct LuotQuet {
    so_dau: AtomicU32,
    hai_mat: AtomicBool,
    dpi: AtomicU32,
    da_nhan: AtomicU32,
    jpeg_q: AtomicU32,
    /// Lượt này quét tự động khổ: trang được làm tròn về khổ chuẩn.
    lam_tron: AtomicBool,
    cho_a3: AtomicBool,
}

pub(crate) struct MayQuetSane {
    scanimage: Option<PathBuf>,
    kha_nang: Mutex<HashMap<String, KhaNang>>,
    luot: LuotQuet,
}

impl MayQuetSane {
    pub fn moi() -> Self {
        Self::voi_duong_dan(tim_scanimage())
    }

    pub fn voi_duong_dan(scanimage: Option<PathBuf>) -> Self {
        Self { scanimage, kha_nang: Mutex::new(HashMap::new()), luot: LuotQuet::default() }
    }

    fn can_scanimage(&self) -> Result<&Path, LoiQuet> {
        self.scanimage.as_deref().ok_or(LoiQuet::KhongCoDsm)
    }

    fn hoi_kha_nang(&self, ma: &str) -> KhaNang {
        if let Some(k) = self.kha_nang.lock().unwrap_or_else(|e| e.into_inner()).get(ma) {
            return k.clone();
        }
        let Ok(sa) = self.can_scanimage() else { return KhaNang::default() };
        let mut lenh = std::process::Command::new(sa);
        lenh.args(["-d", ma, "--help"]);
        // Không đọc được (máy bận, hết giờ): chỉ dùng nhóm cốt lõi và không nhớ, lần sau hỏi lại
        let Ok(dong) = chay_gom_dong(lenh, HAN_HOI_KHA_NANG, |_| false) else { return KhaNang::default() };
        let kn = kha_nang_tu_help(&dong.join("\n"));
        if kn.da_do {
            self.kha_nang.lock().unwrap_or_else(|e| e.into_inner()).insert(ma.to_string(), kn.clone());
        }
        kn
    }
}

impl MayQuet for MayQuetSane {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        let sa = self.can_scanimage()?;
        let mut lenh = std::process::Command::new(sa);
        lenh.arg("-L");
        let dong = chay_gom_dong(lenh, HAN_LIET_KE, |_| false)?;
        let ds = thiet_bi_tu_dau_ra(&dong.join("\n"));
        // Hỏi sẵn khả năng của từng máy để lúc bấm Quét không phải chờ
        for tb in &ds {
            self.hoi_kha_nang(&tb.ma);
        }
        Ok(ds)
    }

    fn kiem_tra_ket_noi(&self, tb: &ThietBi) -> Result<(), LoiQuet> {
        let sa = self.can_scanimage()?;
        let mut lenh = std::process::Command::new(sa);
        lenh.args(["-d", &tb.ma, "-A"]);
        let dong = chay_gom_dong(lenh, HAN_KIEM_TRA, |_| false)?;
        ket_qua_kiem_tra(&dong)
    }

    fn kho_toi_da_mm(&self, tb: &ThietBi) -> Option<(f32, f32)> {
        self.kha_nang.lock().unwrap_or_else(|e| e.into_inner()).get(&tb.ma).and_then(KhaNang::kho_toi_da)
    }

    fn ho_tro_hai_mat(&self, tb: &ThietBi) -> Option<bool> {
        self.kha_nang.lock().unwrap_or_else(|e| e.into_inner()).get(&tb.ma).and_then(KhaNang::hai_mat)
    }

    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        #[cfg(not(unix))]
        {
            let _ = (tb, ch, thu_muc, so_dau);
            Err(LoiQuet::Khac("Quét bằng SANE chỉ có trên macOS và Linux.".into()))
        }
        #[cfg(unix)]
        {
            let sa = self.can_scanimage()?;
            let kn = self.hoi_kha_nang(&tb.ma);
            self.luot.so_dau.store(so_dau, Ordering::SeqCst);
            self.luot.hai_mat.store(ch.mat == Mat::HaiMat, Ordering::SeqCst);
            self.luot.dpi.store(ch.dpi, Ordering::SeqCst);
            self.luot.jpeg_q.store(u32::from(ch.jpeg_q), Ordering::SeqCst);
            self.luot.da_nhan.store(0, Ordering::SeqCst);
            self.luot.lam_tron.store(che_do_tu_dong(ch, &kn), Ordering::SeqCst);
            self.luot.cho_a3.store(kn.kho_toi_da().is_none_or(|(r, c)| r >= 297.0 && c >= 420.0), Ordering::SeqCst);
            let mut doi_so_con = vec!["-c".to_string(), DOAN_SH.to_string(), "sh".to_string(), sa.to_string_lossy().into_owned()];
            doi_so_con.extend(doi_so(tb, ch, thu_muc, so_dau, &kn).into_iter().map(|s| s.to_string_lossy().into_owned()));
            Ok(LenhCon { chuong_trinh: PathBuf::from("/bin/sh"), doi_so: doi_so_con, moi_truong: vec![] })
        }
    }

    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        let png = PathBuf::from(dong.trim());
        let so = so_tu_ten_png(png.file_name()?.to_str()?)?;
        let dpi = self.luot.dpi.load(Ordering::SeqCst);
        let q = self.luot.jpeg_q.load(Ordering::SeqCst).clamp(1, 100) as u8;
        // Ảnh ghi dở hoặc hỏng: bỏ dòng này, lần sau không có trang này (con vẫn chạy tiếp)
        let (duong_dan, rong, cao) = png_sang_jpeg(&png, q, dpi, self.luot.lam_tron.load(Ordering::SeqCst).then(|| self.luot.cho_a3.load(Ordering::SeqCst))).ok()?;
        let idx = so.saturating_sub(self.luot.so_dau.load(Ordering::SeqCst));
        let mat = if self.luot.hai_mat.load(Ordering::SeqCst) && idx % 2 == 1 { MatTrang::Sau } else { MatTrang::Truoc };
        self.luot.da_nhan.fetch_add(1, Ordering::SeqCst);
        Some(SuKienQuet::Trang { duong_dan, mat, dpi, rong, cao })
    }

    fn ket_thuc_tu_thoat(&self, ma: Option<i32>, stderr: &str) -> Option<SuKienQuet> {
        let het_giay = matches!(loi_tu_thoat(ma, stderr), LoiQuet::HetGiay);
        // Khay cạn sau khi đã nhận trang là kết thúc bình thường của lô; khay rỗng ngay từ đầu mới là lỗi
        if het_giay && self.luot.da_nhan.load(Ordering::SeqCst) > 0 {
            return Some(SuKienQuet::Xong);
        }
        Some(SuKienQuet::Loi { loi: loi_tu_thoat(ma, stderr) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP_G1130: &str = "Usage: scanimage [OPTION]...\n\
        Options specific to device `canon_dr:libusb:001:004':\n\
          Scan Mode:\n\
            --source ADF Front|ADF Back|ADF Duplex [ADF Front]\n\
                Selects the scan source.\n\
            --mode Lineart|Halftone|Gray|Color [Lineart]\n\
            --resolution 50..600dpi (in steps of 1) [200]\n\
          Enhancement:\n\
            --swdeskew[=(yes|no)] [no]\n\
            --swcrop[=(yes|no)] [no]\n\
            --swskip=<percent> [0]\n\
            --rollerdeskew[=(yes|no)] [no]\n\
            --df-action Default|Continue|Stop [Default]\n\
            --page-width 0..215.9mm [215.9]\n\
            --page-height 0..355.6mm [279.4]\n";

    fn ch() -> CauHinhQuet {
        CauHinhQuet { dpi: 300, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() }
    }

    fn ghi_png_xam(duong_dan: &Path, rong: u32, cao: u32) {
        image::GrayImage::from_pixel(rong, cao, image::Luma([200])).save(duong_dan).unwrap();
    }

    fn tb() -> ThietBi {
        ThietBi { ma: "canon_dr:libusb:001:004".into(), ten: "CANON DR-G1130 sheetfed scanner".into() }
    }

    fn dung_chuoi(a: &[OsString]) -> Vec<String> {
        a.iter().map(|s| s.to_string_lossy().into_owned()).collect()
    }

    fn day_du() -> KhaNang {
        kha_nang_tu_help(HELP_G1130)
    }

    #[test]
    fn kha_nang_doc_tuy_chon_va_nguon_tu_help() {
        let kn = day_du();
        assert!(kn.da_do && kn.co("swdeskew") && kn.co("df-action") && kn.co("page-width"));
        assert!(!kn.co("khong-co"));
        assert_eq!(kn.nguon, ["ADF Front", "ADF Back", "ADF Duplex"]);
        assert_eq!(kha_nang_tu_help("scanimage: open of device failed"), KhaNang::default());
    }

    #[test]
    fn doi_so_mau_hai_mat_300dpi_day_du() {
        let a = dung_chuoi(&doi_so(&tb(), &ch(), Path::new("/lo/1"), 7, &day_du()));
        let mong_doi = [
            "-d", "canon_dr:libusb:001:004", "--source", "ADF Duplex", "--mode", "Color", "--resolution", "300", "--swdeskew=yes", "--rollerdeskew=yes",
            "--swcrop=yes", "--page-width", "215.9", "--page-height", "355.6", "--swskip=0", "--df-action=Stop", "--format=png", "--batch-print", "--batch-start=7", "--batch=/lo/1/p%06d.png",
        ];
        assert_eq!(a, mong_doi);
    }

    /// Phần liên quan khổ giấy trong `scanimage --help` của Canon DR-M140 (backend canon_dr).
    const HELP_M140: &str = "Options specific to device `canon_dr:libusb:001:005':\n\
          Scan Mode:\n\
            --source ADF Front|ADF Back|ADF Duplex [ADF Front]\n\
            --mode Lineart|Halftone|Gray|Color [Lineart]\n\
            --resolution 100..600dpi (in steps of 1) [200]\n\
          Geometry:\n\
            --page-width 0..219.428mm (in steps of 0.0001) [215.872]\n\
            --page-height 0..355.554mm (in steps of 0.0001) [279.364]\n\
            -l 0..219.428mm (in steps of 0.0001) [0]\n\
            -t 0..355.554mm (in steps of 0.0001) [0]\n\
            -x 0..219.428mm (in steps of 0.0001) [215.872]\n\
            -y 0..355.554mm (in steps of 0.0001) [279.364]\n\
          Enhancement:\n\
            --swcrop[=(yes|no)] [no]\n\
            --swdeskew[=(yes|no)] [no]\n\
            --rollerdeskew[=(yes|no)] [no]\n\
            --df-length[=(yes|no)] [no]\n";

    fn sau(a: &[String], khoa: &str) -> String {
        let i = a.iter().position(|s| s == khoa).unwrap_or_else(|| panic!("thiếu {khoa} trong {a:?}"));
        a[i + 1].clone()
    }

    #[test]
    fn kha_nang_m140_doc_vung_quet_toi_da_tu_khoang_gia_tri() {
        let kn = kha_nang_tu_help(HELP_M140);
        assert_eq!(kn.kho_toi_da(), Some((219.428, 355.554)));
        assert!(["l", "t", "x", "y", "page-width", "swcrop"].iter().all(|o| kn.co(o)));
        assert_eq!(day_du().kho_toi_da(), Some((215.9, 355.6)));
        assert_eq!(KhaNang::default().kho_toi_da(), None);
    }

    #[test]
    fn doi_so_tu_dong_lay_vung_lon_nhat_cua_may_va_bat_swcrop() {
        let a = dung_chuoi(&doi_so(&tb(), &ch(), Path::new("/lo"), 1, &kha_nang_tu_help(HELP_M140)));
        assert_eq!(sau(&a, "--page-width"), "219.428");
        assert!(a.contains(&"--swcrop=yes".to_string()));
        assert_eq!(sau(&a, "--page-height"), "355.554");
        assert_eq!((sau(&a, "-l"), sau(&a, "-t"), sau(&a, "-x"), sau(&a, "-y")), ("0".into(), "0".into(), "219.428".into(), "355.554".into()));
    }

    #[test]
    fn doi_so_a4_dat_dung_khoi_giay_va_tat_swcrop() {
        let c = CauHinhQuet { kho_giay: KhoGiay::A4, tu_kho: false, ..ch() };
        let a = dung_chuoi(&doi_so(&tb(), &c, Path::new("/lo"), 1, &kha_nang_tu_help(HELP_M140)));
        assert!(a.contains(&"--swcrop=no".to_string()) && !a.contains(&"--swcrop=yes".to_string()));
        assert_eq!((sau(&a, "--page-width"), sau(&a, "--page-height")), ("210".into(), "297".into()));
        assert_eq!((sau(&a, "-l"), sau(&a, "-t"), sau(&a, "-x"), sau(&a, "-y")), ("0".into(), "0".into(), "210".into(), "297".into()));
        // Thứ tự: khổ giấy đặt trước vùng quét
        let vi_tri = |k: &str| a.iter().position(|s| s == k).unwrap();
        assert!(vi_tri("--page-width") < vi_tri("-x"));
    }

    #[test]
    fn doi_so_a3_tren_may_nho_hon_bi_gioi_han_o_vung_toi_da() {
        let c = CauHinhQuet { kho_giay: KhoGiay::A3, tu_kho: false, ..ch() };
        let a = dung_chuoi(&doi_so(&tb(), &c, Path::new("/lo"), 1, &kha_nang_tu_help(HELP_M140)));
        assert_eq!((sau(&a, "--page-width"), sau(&a, "--page-height")), ("219.428".into(), "355.554".into()));
        let may_a3 = kha_nang_tu_help("--resolution 50..600dpi [200]\n--page-width 0..304.8mm [215.9]\n--page-height 0..431.8mm [279.4]\n--swcrop[=(yes|no)] [no]\n");
        let a = dung_chuoi(&doi_so(&tb(), &c, Path::new("/lo"), 1, &may_a3));
        assert_eq!((sau(&a, "--page-width"), sau(&a, "--page-height")), ("297".into(), "420".into()));
    }

    #[test]
    fn lam_tron_kho_ve_khoi_chuan_trong_4_phan_tram() {
        // A4 ở 300 dpi: 2480 × 3508 px; lệch nhẹ do cắt theo mép vẫn về đúng A4
        assert_eq!(lam_tron_kho(2480, 3508, 300, false), Some((2480, 3508)));
        assert_eq!(lam_tron_kho(2440, 3450, 300, false), Some((2480, 3508)));
        assert_eq!(lam_tron_kho(2520, 3560, 300, false), Some((2480, 3508)));
        // Letter khác A4 hơn 4% ở chiều cao nên không nhầm
        assert_eq!(lam_tron_kho(2550, 3300, 300, false), Some((2550, 3300)));
        // A5 và Legal
        assert_eq!(lam_tron_kho(1750, 2480, 300, false), Some((1748, 2480)));
        assert_eq!(lam_tron_kho(2550, 4200, 300, false), Some((2550, 4200)));
        // Tờ nằm ngang giữ nguyên hướng
        assert_eq!(lam_tron_kho(3500, 2470, 300, false), Some((3508, 2480)));
        // Khổ lạ: giữ nguyên
        assert_eq!(lam_tron_kho(1500, 1500, 300, false), None);
        // A3 chỉ khi máy hỗ trợ
        assert_eq!(lam_tron_kho(3508, 4961, 300, false), None);
        assert_eq!(lam_tron_kho(3500, 4950, 300, true), Some((3508, 4961)));
        assert_eq!(lam_tron_kho(0, 100, 300, true), None);
    }

    #[test]
    fn trang_tu_dong_khoi_giay_duoc_dua_ve_dung_kich_thuoc_chuan_va_dem_trang() {
        let d = std::env::temp_dir().join(format!("dema4_sc_ssn_kho_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // Hai lần quét cùng một tờ A4 cho chiều dài khác nhau (thiếu / thừa vài mm) đều ra đúng 2480 × 3508
        for (i, (r, c)) in [(2455u32, 3470u32), (2490, 3520)].into_iter().enumerate() {
            let png = d.join(format!("p{:06}.png", i + 1));
            ghi_png_xam(&png, r, c);
            let (jpg, rong, cao) = png_sang_jpeg(&png, 90, 300, Some(false)).unwrap();
            assert_eq!((rong, cao), (2480, 3508));
            let anh = image::open(jpg).unwrap();
            assert_eq!((anh.width(), anh.height()), (2480, 3508));
            assert!(!anh.color().has_color(), "ảnh xám vẫn là xám");
        }
        // Không bật làm tròn thì giữ nguyên
        let png = d.join("p000009.png");
        ghi_png_xam(&png, 2455, 3470);
        assert_eq!(png_sang_jpeg(&png, 90, 300, None).map(|(_, r, c)| (r, c)), Ok((2455, 3470)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn doi_so_xam_mot_mat_tat_nghieng_va_tu_kho_thi_lay_a4() {
        let c = CauHinhQuet { dpi: 600, mau: Mau::Xam, mat: Mat::MotMat, nghieng: false, tu_kho: false, trung_nap: false, ..ch() };
        let a = dung_chuoi(&doi_so(&tb(), &c, Path::new("/lo"), 1, &day_du()));
        let co = |x: &str| a.iter().any(|s| s == x);
        assert!(co("ADF Front") && co("Gray") && co("600") && co("--swdeskew=no") && co("--swcrop=no"));
        assert!(!co("--rollerdeskew=yes") && !co("--df-action=Stop"));
        let i = a.iter().position(|s| s == "--page-width").unwrap();
        assert_eq!(&a[i..i + 4], ["--page-width", "210", "--page-height", "297"]);
        assert!(co("--swskip=0"), "luôn tắt bỏ trang trắng ở backend");
    }

    #[test]
    fn doi_so_chua_do_duoc_kha_nang_chi_dung_nhom_cot_loi() {
        let a = dung_chuoi(&doi_so(&tb(), &ch(), Path::new("/lo"), 1, &KhaNang::default()));
        assert!(a.iter().all(|s| !s.starts_with("--sw") && !s.starts_with("--df") && !s.starts_with("--roller")));
        assert!(a.contains(&"ADF Duplex".to_string()) && a.contains(&"--format=png".to_string()));
    }

    #[test]
    fn doi_so_may_khong_co_duplex_thi_dung_mat_truoc_va_khong_nhan_doi_phan_tram_sai() {
        let kn = kha_nang_tu_help("--source ADF Front|ADF Back [ADF Front]\n--resolution 50..600dpi [200]\n");
        let a = dung_chuoi(&doi_so(&tb(), &ch(), Path::new("/lo"), 1, &kn));
        assert!(a.contains(&"ADF Front".to_string()));
        // Thư mục có % (vd "100%") phải nhân đôi vì --batch là mẫu printf
        let a = dung_chuoi(&doi_so(&tb(), &ch(), Path::new("/Tài liệu số/100% xong"), 1, &day_du()));
        assert_eq!(a.last().unwrap(), "--batch=/Tài liệu số/100%% xong/p%06d.png");
    }

    #[test]
    fn chat_luong_jpeg_cua_ho_so_den_dung_file_ghi_ra() {
        let d = std::env::temp_dir().join(format!("dema4_sc_ssn_cl_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // Ảnh có nhiều chi tiết để hai mức chất lượng cho kích thước khác nhau rõ rệt
        let anh = image::RgbImage::from_fn(200, 150, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 11 % 256) as u8, ((x * y) % 256) as u8]));
        let kich_thuoc = |q: u8| {
            let png = d.join(format!("p{q:06}.png"));
            anh.save(&png).unwrap();
            let (jpg, r, c) = png_sang_jpeg(&png, q, 300, None).unwrap();
            assert_eq!((r, c), (200, 150));
            std::fs::metadata(jpg).unwrap().len()
        };
        let (cao, thap) = (kich_thuoc(100), kich_thuoc(50));
        assert!(cao > thap * 2, "q100 {cao} byte so với q50 {thap} byte");
        assert!(png_sang_jpeg(&d.join("khong_co.png"), 90, 300, None).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ho_tro_hai_mat_theo_nguon_may_bao() {
        let may = MayQuetSane::voi_duong_dan(None);
        assert_eq!(may.ho_tro_hai_mat(&tb()), None, "chưa hỏi máy");
        may.kha_nang.lock().unwrap().insert(tb().ma, day_du());
        assert_eq!(may.ho_tro_hai_mat(&tb()), Some(true));
        let mot_mat = kha_nang_tu_help("--source ADF Front|ADF Back [ADF Front]\n--resolution 50..600dpi [200]\n");
        may.kha_nang.lock().unwrap().insert(tb().ma, mot_mat);
        assert_eq!(may.ho_tro_hai_mat(&tb()), Some(false));
    }

    #[test]
    fn liet_ke_chi_giu_may_canon_dr() {
        let dau_ra = "device `canon_dr:libusb:001:004' is a CANON DR-G1130 sheetfed scanner\n\
            device `genesys:libusb:001:005' is a Canon LiDE 220 flatbed scanner\n\
            device `canon_dr:libusb:001:006' is a CANON DR-G1100 sheetfed scanner\n\
            device `v4l:/dev/video0' is a Noname Integrated Camera virtual device\n";
        let ds = thiet_bi_tu_dau_ra(dau_ra);
        assert_eq!(ds.len(), 2);
        assert_eq!((ds[0].ma.as_str(), ds[0].ten.as_str()), ("canon_dr:libusb:001:004", "CANON DR-G1130 sheetfed scanner"));
        assert_eq!(ds[1].ma, "canon_dr:libusb:001:006");
        assert!(thiet_bi_tu_dau_ra("\nNo scanners were identified.\n").is_empty());
    }

    #[test]
    fn doc_dong_tieng_viet_va_dau_cach_doc_kich_thuoc_tu_header() {
        let d = std::env::temp_dir().join(format!("dema4_sc_ssn_{}/Tài liệu số", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let png = d.join("p000009.png");
        let tep = d.join("p000009.jpg");
        ghi_png_xam(&png, 50, 40);

        let may = MayQuetSane::voi_duong_dan(None);
        may.luot.so_dau.store(8, Ordering::SeqCst);
        may.luot.hai_mat.store(true, Ordering::SeqCst);
        may.luot.dpi.store(300, Ordering::SeqCst);
        may.luot.jpeg_q.store(100, Ordering::SeqCst);
        let sk = may.doc_dong(&format!("{}\n", png.display())).unwrap();
        // p000009 là trang thứ hai (lẻ so với số đầu 8) của lô hai mặt: mặt sau
        assert_eq!(sk, SuKienQuet::Trang { duong_dan: tep.clone(), mat: MatTrang::Sau, dpi: 300, rong: 50, cao: 40 });
        assert!(may.doc_dong("scanimage: rác").is_none());
        assert!(tep.exists() && !png.exists(), "PNG đã được nén thành JPEG rồi xoá");
        assert!(may.doc_dong(&d.join("p000010.png").to_string_lossy()).is_none(), "file chưa có thì bỏ");
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn loi_tu_thoat_anh_xa_chuoi_trang_thai_va_chuoi_la_giu_nguyen_van() {
        assert_eq!(loi_tu_thoat(Some(7), "scanimage: Document feeder out of documents"), LoiQuet::HetGiay);
        assert_eq!(loi_tu_thoat(Some(1), "scanimage: Document feeder jammed"), LoiQuet::KetGiay);
        assert_eq!(loi_tu_thoat(Some(1), "scanimage: open of device canon_dr:libusb:001:004 failed: Error during device I/O"), LoiQuet::MatKetNoi);
        assert_eq!(loi_tu_thoat(Some(1), "scanimage: no SANE devices found"), LoiQuet::Khac("scanimage: no SANE devices found".into()));
        assert!(matches!(loi_tu_thoat(Some(1), "x: Device busy"), LoiQuet::Khac(s) if s.contains("bận")));
        assert_eq!(loi_tu_thoat(Some(1), "  "), LoiQuet::MatKetNoi);
    }

    #[test]
    fn khay_can_sau_khi_co_trang_la_xong_con_khay_rong_tu_dau_la_loi() {
        let may = MayQuetSane::voi_duong_dan(None);
        let het = "scanimage: Document feeder out of documents";
        assert_eq!(may.ket_thuc_tu_thoat(Some(7), het), Some(SuKienQuet::Loi { loi: LoiQuet::HetGiay }));
        may.luot.da_nhan.store(3, Ordering::SeqCst);
        assert_eq!(may.ket_thuc_tu_thoat(Some(7), het), Some(SuKienQuet::Xong));
        assert_eq!(may.ket_thuc_tu_thoat(Some(1), "Document feeder jammed"), Some(SuKienQuet::Loi { loi: LoiQuet::KetGiay }));
    }

    #[test]
    fn tim_scanimage_theo_thu_tu_ung_vien_roi_path() {
        let g = std::env::temp_dir().join(format!("dema4_sc_tim_{}", std::process::id()));
        let (a, b, c) = (g.join("a"), g.join("b"), g.join("c"));
        for d in [&a, &b, &c] {
            std::fs::create_dir_all(d).unwrap();
        }
        let tao = |d: &Path, quyen: bool| {
            let p = d.join("scanimage");
            std::fs::write(&p, "#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(if quyen { 0o755 } else { 0o644 })).unwrap();
            }
            let _ = quyen;
            p
        };
        let (pa, pb, pc) = (tao(&a, false), tao(&b, true), tao(&c, true));
        let path = std::env::join_paths([&c]).unwrap();
        // Ứng viên đứng trước PATH; file không có quyền chạy thì bỏ qua
        let ung_vien = [a.clone(), b.clone()];
        #[cfg(unix)]
        assert_eq!(tim_trong(&ung_vien, Some(path.clone())), Some(pb.clone()));
        #[cfg(unix)]
        assert_eq!(tim_trong(&[a.clone()], Some(path)), Some(pc.clone()));
        assert_eq!(tim_trong(&[g.join("khong-co")], None), None);
        let _ = (pa, pb, pc, ung_vien);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn thieu_scanimage_bao_huong_dan_cai() {
        let may = MayQuetSane::voi_duong_dan(None);
        assert_eq!(may.liet_ke(), Err(LoiQuet::KhongCoDsm));
        #[cfg(not(windows))]
        assert!(LoiQuet::KhongCoDsm.chu().contains("brew install sane-backends"));
    }

    #[test]
    fn ket_qua_kiem_tra_nhan_danh_sach_tuy_chon_va_tu_choi_dau_ra_trong() {
        let dong = |s: &str| s.lines().map(String::from).collect::<Vec<_>>();
        assert_eq!(ket_qua_kiem_tra(&dong("All options specific to device `canon_dr:x':\n  Scan Mode:\n    --source ADF Front")), Ok(()));
        assert_eq!(ket_qua_kiem_tra(&dong("    --mode Lineart|Gray|Color")), Ok(()));
        assert_eq!(ket_qua_kiem_tra(&[]), Err(LoiQuet::KhongThayMay));
        assert_eq!(ket_qua_kiem_tra(&dong("rác")), Err(LoiQuet::KhongThayMay));
    }

    #[test]
    fn kiem_tra_thieu_scanimage_bao_khong_co_dsm() {
        let tb = ThietBi { ma: "m".into(), ten: "M".into() };
        assert_eq!(MayQuetSane::voi_duong_dan(None).kiem_tra_ket_noi(&tb), Err(LoiQuet::KhongCoDsm));
    }

    #[cfg(unix)]
    #[test]
    fn kiem_tra_chay_scanimage_hoi_tuy_chon_cua_dung_may() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("dema4_sc_ssn_kt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let sa = d.join("scanimage");
        // Chỉ máy "tot" mở được; máy khác báo lỗi ở stderr và không in gì ra stdout
        let script = "#!/bin/sh\n[ \"$1 $2 $3\" = \"-d tot -A\" ] && { echo \"All options specific to device 'tot':\"; echo '    --mode Gray'; exit 0; }\necho 'scanimage: open of device failed' >&2\nexit 1\n";
        std::fs::write(&sa, script).unwrap();
        std::fs::set_permissions(&sa, std::fs::Permissions::from_mode(0o755)).unwrap();
        let may = MayQuetSane::voi_duong_dan(Some(sa));
        assert_eq!(may.kiem_tra_ket_noi(&ThietBi { ma: "tot".into(), ten: "T".into() }), Ok(()));
        assert_eq!(may.kiem_tra_ket_noi(&ThietBi { ma: "hong".into(), ten: "H".into() }), Err(LoiQuet::KhongThayMay));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    mod tien_trinh_that {
        use super::*;
        use crate::chuc_nang::scan_canon::core::tien_trinh::{ChayTienTrinh, HanCho};
        use std::os::unix::fs::PermissionsExt;
        use std::sync::mpsc::Receiver;
        use std::sync::Arc;
        use std::time::Instant;

        /// `scanimage` giả: ghi lại đối số, mỗi `nhip` ghi một JPEG theo mẫu `--batch`, in tên file; dừng êm khi nhận SIGTERM.
        fn scanimage_gia(d: &Path, so_trang: u32, nhip: &str, loi_cuoi: &str, ma_thoat: i32) -> PathBuf {
            std::fs::create_dir_all(d).unwrap();
            let mau = d.join("mau.png");
            ghi_png_xam(&mau, 30, 20);
            let sa = d.join("scanimage");
            let script = format!(
                "#!/bin/sh\nfor a in \"$@\"; do [ \"$a\" = --help ] && exit 0; done\nfor a in \"$@\"; do echo \"$a\" >> '{log}'; case \"$a\" in --batch=*) pat=\"${{a#--batch=}}\";; --batch-start=*) n=\"${{a#--batch-start=}}\";; esac; done\n\
                 stop=0\ntrap 'stop=1' TERM\ni=0\nwhile [ $i -lt {so_trang} ] && [ $stop -eq 0 ]; do\n  f=$(printf \"$pat\" $((n+i)))\n  cp '{mau}' \"$f\"\n  echo \"$f\"\n  i=$((i+1))\n  sleep {nhip}\ndone\n\
                 [ $stop -eq 1 ] && exit 0\n{loi_cuoi}\nexit {ma_thoat}\n",
                log = d.join("doi_so.txt").display(),
                mau = mau.display(),
            );
            std::fs::write(&sa, script).unwrap();
            std::fs::set_permissions(&sa, std::fs::Permissions::from_mode(0o755)).unwrap();
            sa
        }

        fn chay(may: &Arc<MayQuetSane>, thu_muc: &Path) -> (ChayTienTrinh, Receiver<SuKienQuet>) {
            // App tạo sẵn thư mục lô; máy giả không có `--help` thật nên chỉ dùng nhóm cốt lõi
            std::fs::create_dir_all(thu_muc).unwrap();
            ChayTienTrinh::bat_dau(Arc::clone(may) as Arc<dyn MayQuet>, &tb(), &ch(), thu_muc, 1, HanCho { im_lang: Duration::from_secs(20), dung: Duration::from_secs(10) }).unwrap()
        }

        fn thu_muc(ten: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("dema4_sc_ssn_{ten}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            d
        }

        #[test]
        fn quet_den_khi_khay_can_la_xong_binh_thuong() {
            let d = thu_muc("can");
            let sa = scanimage_gia(&d, 4, "0.01", "echo 'scanimage: Document feeder out of documents' >&2", 7);
            let may = Arc::new(MayQuetSane::voi_duong_dan(Some(sa)));
            let (_tt, nhan) = chay(&may, &d.join("lo"));
            let sk: Vec<_> = nhan.iter().collect();
            let trang = sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count();
            assert_eq!(trang, 4);
            assert_eq!(sk.last(), Some(&SuKienQuet::Xong));
            assert!(matches!(&sk[1], SuKienQuet::Trang { mat: MatTrang::Sau, rong: 30, cao: 20, .. }));
            let log = std::fs::read_to_string(d.join("doi_so.txt")).unwrap();
            assert!(log.contains("--format=png") && log.contains("--batch-print") && log.contains("--source\nADF Duplex"));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn khay_rong_tu_dau_bao_het_giay() {
            let d = thu_muc("rong");
            let sa = scanimage_gia(&d, 0, "0.01", "echo 'scanimage: Document feeder out of documents' >&2", 7);
            let may = Arc::new(MayQuetSane::voi_duong_dan(Some(sa)));
            let (_tt, nhan) = chay(&may, &d.join("lo"));
            let sk: Vec<_> = nhan.iter().collect();
            assert_eq!(sk, vec![SuKienQuet::Loi { loi: LoiQuet::HetGiay }]);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn dung_em_bang_tin_hieu_trong_vai_giay_va_giu_trang_da_ghi() {
            let d = thu_muc("dung");
            let sa = scanimage_gia(&d, 1000, "0.1", "", 0);
            let may = Arc::new(MayQuetSane::voi_duong_dan(Some(sa)));
            let (tt, nhan) = chay(&may, &d.join("lo"));
            // Chờ trang đầu rồi dừng
            assert!(matches!(nhan.recv_timeout(Duration::from_secs(10)), Ok(SuKienQuet::Trang { .. })));
            let t = Instant::now();
            tt.dung();
            let con_lai: Vec<_> = nhan.iter().collect();
            assert!(t.elapsed() < Duration::from_secs(5), "dừng êm, không chờ hết giờ kill: {:?}", t.elapsed());
            assert_eq!(con_lai.last(), Some(&SuKienQuet::Xong));
            let so_trang = 1 + con_lai.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count();
            assert!(so_trang < 1000);
            assert!(d.join("lo/p000001.jpg").exists());
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn bo_phien_giua_chung_khong_de_scanimage_mo_coi() {
            let d = thu_muc("modoi");
            let sa = scanimage_gia(&d, 1000, "0.1", "", 0);
            let may = Arc::new(MayQuetSane::voi_duong_dan(Some(sa)));
            let (tt, nhan) = chay(&may, &d.join("lo"));
            assert!(matches!(nhan.recv_timeout(Duration::from_secs(10)), Ok(SuKienQuet::Trang { .. })));
            drop(tt);
            // Sau khi app bỏ phiên, stdin đóng → đoạn sh canh gửi SIGTERM: ngừng ghi trang mới
            std::thread::sleep(Duration::from_millis(1500));
            let dem = |p: &Path| std::fs::read_dir(p).unwrap().count();
            let truoc = dem(&d.join("lo"));
            std::thread::sleep(Duration::from_millis(800));
            assert_eq!(dem(&d.join("lo")), truoc, "không còn ghi thêm trang");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn doi_so_loi_scanimage_that_bai_kem_stderr() {
            let d = thu_muc("loi");
            let sa = scanimage_gia(&d, 1, "0.01", "echo 'scanimage: Document feeder jammed' >&2", 1);
            let may = Arc::new(MayQuetSane::voi_duong_dan(Some(sa)));
            let (_tt, nhan) = chay(&may, &d.join("lo"));
            let sk: Vec<_> = nhan.iter().collect();
            assert_eq!(sk.last(), Some(&SuKienQuet::Loi { loi: LoiQuet::KetGiay }));
            assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count(), 1);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
