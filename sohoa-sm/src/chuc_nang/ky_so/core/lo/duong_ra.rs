//! Đường dẫn file đã ký: cạnh file gốc, hoặc thư mục `<nguồn>_signed` trong thư mục đích đã chọn (giữ cấu trúc thư mục
//! con, tên file như gốc), xử lý trùng tên,
//! ghi nguyên tử. Không bao giờ ghi vào file gốc.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::chuc_nang::ky_so::core::cau_hinh::OutputMode;
use crate::chuc_nang::ky_so::core::hang_so::output;
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};

/// Gặp file kết quả đã có.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum XuLyTrung {
    /// Giữ cả hai: thêm ` (1)`, ` (2)`… vào tên mới.
    #[default]
    GiuCaHai,
    /// Ghi đè bản đã ký trước (không bao giờ là file gốc).
    GhiDe,
}

#[derive(Debug, Clone, Default)]
pub struct TuyChonRa {
    pub che_do: OutputMode,
    pub trung: XuLyTrung,
    /// Thư mục người dùng đã chọn để ký cả thư mục (`FileNguon::goc`).
    pub thu_muc_goc: Vec<PathBuf>,
    /// Thư mục người dùng chọn để ghi kết quả (kiểu [`OutputMode::Folder`]). `None`: thư mục `_DaKySo` cạnh nguồn
    /// như bản cũ.
    pub thu_muc_dich: Option<PathBuf>,
}

/// Một dòng của bảng "nơi lưu dự kiến", để hỏi người dùng khi đã có file trùng tên.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaDuKien {
    pub nguon: PathBuf,
    pub ra: PathBuf,
    /// Đã có file ở đường dẫn này.
    pub da_co: bool,
}

/// Thư mục đã chọn chứa `nguon` (sâu nhất) và đường dẫn tương đối của thư mục chứa file so với nó.
fn goc_chua(nguon: &Path, opt: &TuyChonRa) -> Option<(PathBuf, PathBuf)> {
    let cha = nguon.parent()?;
    opt.thu_muc_goc
        .iter()
        .filter_map(|r| cha.strip_prefix(r).ok().map(|rel| (r.clone(), rel.to_path_buf())))
        .max_by_key(|(r, _)| r.components().count())
}

/// Thư mục song song `<tên thư mục>_DaKySo` cùng cấp. Thư mục không có tên (gốc ổ đĩa) thì dùng `_DaKySo` bên trong
/// nó; tên này khớp quy tắc bỏ qua của bước liệt kê nên không bị ký lại.
fn thu_muc_song_song(goc: &Path) -> PathBuf {
    match (goc.file_name(), goc.parent()) {
        (Some(ten), Some(cha)) => cha.join(format!("{}{}", ten.to_string_lossy(), output::SIGNED_FOLDER_SUFFIX)),
        _ => goc.join(output::SIGNED_FOLDER_SUFFIX),
    }
}

/// Thư mục kết quả trên cùng khi ghi vào thư mục đích `dich`: `<dich>/<tên thư mục nguồn>_signed` với file thuộc một
/// thư mục đã mở; file mở lẻ thì ghi thẳng vào `dich`.
fn goc_trong_dich(dich: &Path, goc: Option<&Path>) -> PathBuf {
    match goc.and_then(Path::file_name) {
        Some(ten) => dich.join(format!("{}{}", ten.to_string_lossy(), output::SIGNED_FILE_SUFFIX)),
        None => dich.to_path_buf(),
    }
}

/// Thư mục chứa file kết quả của `nguon`.
pub fn thu_muc_ra(nguon: &Path, opt: &TuyChonRa) -> PathBuf {
    let cha = nguon.parent().unwrap_or(Path::new("."));
    if opt.che_do != OutputMode::Folder {
        return cha.to_path_buf();
    }
    if let Some(dich) = &opt.thu_muc_dich {
        return match goc_chua(nguon, opt) {
            Some((goc, rel)) => goc_trong_dich(dich, Some(&goc)).join(rel),
            None => goc_trong_dich(dich, None),
        };
    }
    match goc_chua(nguon, opt) {
        Some((goc, rel)) => thu_muc_song_song(&goc).join(rel),
        None => thu_muc_song_song(cha),
    }
}

/// Thư mục kết quả trên cùng, để giao diện mở.
pub fn thu_muc_ra_tren_cung(nguon: &Path, opt: &TuyChonRa) -> PathBuf {
    if opt.che_do == OutputMode::Folder {
        let goc = goc_chua(nguon, opt).map(|(g, _)| g);
        if let Some(dich) = &opt.thu_muc_dich {
            return goc_trong_dich(dich, goc.as_deref());
        }
        if let Some(goc) = goc {
            return thu_muc_song_song(&goc);
        }
    }
    thu_muc_ra(nguon, opt)
}

/// Tên file kết quả (chưa thêm ` (n)`, chưa có `.pdf`).
fn ten_ra(nguon: &Path, opt: &TuyChonRa) -> String {
    let stem = nguon.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "van-ban".into());
    match opt.che_do {
        OutputMode::Folder | OutputMode::Overwrite => stem,
        OutputMode::Beside => format!("{stem}{}", output::SIGNED_FILE_SUFFIX),
    }
}

pub fn cung_duong_dan(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Nơi lưu dự kiến của từng file (chưa tính ` (n)` của chế độ giữ cả hai).
pub fn ke_hoach(files: &[PathBuf], opt: &TuyChonRa) -> Vec<RaDuKien> {
    files
        .iter()
        .map(|nguon| {
            if opt.che_do == OutputMode::Overwrite {
                return RaDuKien { nguon: nguon.clone(), ra: nguon.clone(), da_co: false };
            }
            let ra = thu_muc_ra(nguon, opt).join(format!("{}.pdf", ten_ra(nguon, opt)));
            RaDuKien { nguon: nguon.clone(), da_co: ra.is_file() && !cung_duong_dan(&ra, nguon), ra }
        })
        .collect()
}

/// Chọn đường dẫn kết quả cho cả lô, an toàn khi nhiều luồng gọi: không trùng file đã có (trừ khi ghi đè), không
/// trùng kết quả khác trong lô, và không là một file nguồn — trừ chế độ [`OutputMode::Overwrite`], khi kết quả thay
/// chính file nguồn.
pub struct GiuCho<'a> {
    opt: &'a TuyChonRa,
    nguon: HashSet<String>,
    /// Tên kết quả đã giữ (khoá viết thường), và tên đã giữ của từng file nguồn: file được ký lại trong cùng lô (sau
    /// khi rút token / ổ đầy) nhận lại đúng tên cũ, không thành "(1)".
    da_giu: Mutex<(HashSet<String>, HashMap<String, PathBuf>)>,
}

fn khoa(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

impl<'a> GiuCho<'a> {
    pub fn moi(opt: &'a TuyChonRa, files: &[PathBuf]) -> Self {
        Self { opt, nguon: files.iter().map(|f| khoa(f)).collect(), da_giu: Mutex::new((HashSet::new(), HashMap::new())) }
    }

    pub fn giu(&self, nguon: &Path) -> Result<PathBuf> {
        if self.opt.che_do == OutputMode::Overwrite {
            // Ghi đè: kết quả thay chính file nguồn (ghi qua file tạm rồi đổi tên, xem `ghi_nguyen_tu`)
            return Ok(nguon.to_path_buf());
        }
        let dir = thu_muc_ra(nguon, self.opt);
        std::fs::create_dir_all(&dir).map_err(|e| {
            let ma = if la_day_o(&e) { ErrorCode::DiskFull } else { ErrorCode::OutputFolderInvalid };
            LoiKy::new(ma, format!("Không tạo được thư mục lưu {}: {e}", dir.display()))
        })?;
        let stem = ten_ra(nguon, self.opt);
        let mut guard = self.da_giu.lock().unwrap_or_else(PoisonError::into_inner);
        let (da_giu, theo_nguon) = &mut *guard;
        let k_nguon = khoa(nguon);
        if let Some(cu) = theo_nguon.get(&k_nguon) {
            return Ok(cu.clone());
        }
        for n in 0..10_000 {
            let ten = if n == 0 { format!("{stem}.pdf") } else { format!("{stem} ({n}).pdf") };
            let path = dir.join(ten);
            let k = khoa(&path);
            if da_giu.contains(&k) || self.nguon.contains(&k) || cung_duong_dan(&path, nguon) {
                continue;
            }
            if path.exists() && self.opt.trung == XuLyTrung::GiuCaHai {
                continue;
            }
            da_giu.insert(k);
            theo_nguon.insert(k_nguon, path.clone());
            return Ok(path);
        }
        Err(LoiKy::new(ErrorCode::OutputExists, "Không chọn được tên file kết quả chưa có."))
    }
}

/// Lỗi ghi vì ổ đĩa hết chỗ (hoặc hết hạn mức dung lượng của người dùng).
pub fn la_day_o(e: &std::io::Error) -> bool {
    use std::io::ErrorKind;
    if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) {
        return true;
    }
    // ENOSPC / EDQUOT (Unix); ERROR_HANDLE_DISK_FULL / ERROR_DISK_FULL (Windows)
    let ma: &[i32] = if cfg!(windows) { &[39, 112] } else if cfg!(target_os = "macos") { &[28, 69] } else { &[28, 122] };
    e.raw_os_error().is_some_and(|c| ma.contains(&c))
}

/// Ghi qua file tạm cùng thư mục rồi đổi tên (thử lại trong khoảng 1 giây nếu file đích đang bận); lỗi thì không để
/// lại file tạm.
pub fn ghi_nguyen_tu(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tam = path.as_os_str().to_owned();
    tam.push(output::TEMP_EXTENSION);
    let tam = PathBuf::from(tam);
    let loi = |e: std::io::Error| {
        if la_day_o(&e) {
            LoiKy::new(ErrorCode::DiskFull, format!("Ổ đĩa đầy, không ghi được {}: {e}", path.display()))
        } else {
            LoiKy::new(ErrorCode::OutputFolderInvalid, format!("Không ghi được {}: {e}", path.display()))
        }
    };
    std::fs::write(&tam, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&tam);
        loi(e)
    })?;
    // File đích có thể đang bị nơi khác mở trong chốc lát (luồng kiểm chữ ký, phần mềm diệt virus): trên Windows lúc
    // đó không thay được, nên thử lại vài lần trước khi báo lỗi.
    let mut lan = 0;
    loop {
        match std::fs::rename(&tam, path) {
            Ok(()) => return Ok(()),
            Err(_) if lan < 5 => {
                lan += 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tam);
                return Err(loi(e));
            }
        }
    }
}
