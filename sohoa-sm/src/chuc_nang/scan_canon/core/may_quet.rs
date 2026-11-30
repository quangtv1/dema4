//! Kiểu dữ liệu chung và trait backend máy quét.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

// Tên biến được lưu nguyên văn trong hồ sơ JSON: không đổi tên để hồ sơ đã lưu vẫn đọc được
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mau {
    Mau,
    /// Xám 8 bit. Không còn ở giao diện: hồ sơ cũ lưu Xám được chuyển thành Màu khi đọc.
    Xam,
    /// Đen trắng: máy quét ở chế độ xám rồi app nhị phân hoá từng trang (ngưỡng Otsu) và ghi lại JPEG xám.
    DenTrang,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mat {
    MotMat,
    HaiMat,
}

/// Mặt của tờ giấy mà ảnh trang đại diện.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatTrang {
    Truoc,
    Sau,
}

/// Khổ giấy của lần quét. Tên biến được lưu nguyên văn trong hồ sơ JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum KhoGiay {
    /// Máy tự phát hiện khổ từng tờ.
    #[default]
    TuDong,
    A4,
    A3,
}

impl KhoGiay {
    pub const TAT_CA: [KhoGiay; 3] = [KhoGiay::TuDong, KhoGiay::A4, KhoGiay::A3];

    pub fn ten(self) -> &'static str {
        match self {
            KhoGiay::TuDong => "Tự động phát hiện",
            KhoGiay::A4 => "A4 (210 × 297 mm)",
            KhoGiay::A3 => "A3 (297 × 420 mm)",
        }
    }

    /// Kích thước cố định (rộng, cao) theo mm; tự động thì `None`.
    pub fn mm(self) -> Option<(f32, f32)> {
        match self {
            KhoGiay::TuDong => None,
            KhoGiay::A4 => Some((210.0, 297.0)),
            KhoGiay::A3 => Some((297.0, 420.0)),
        }
    }
}

/// Tham số một lần nạp giấy, gửi cho tiến trình con.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CauHinhQuet {
    pub dpi: u32,
    pub mau: Mau,
    pub mat: Mat,
    pub jpeg_q: u8,
    pub nghieng: bool,
    /// Tự cắt theo mép giấy (chỉ khi khổ giấy là tự động).
    pub tu_kho: bool,
    pub trung_nap: bool,
    #[serde(default)]
    pub kho_giay: KhoGiay,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThietBi {
    pub ma: String,
    pub ten: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoiQuet {
    KhongCoDsm,
    KhongThayMay,
    NapChong,
    KetGiay,
    HetGiay,
    MatKetNoi,
    Treo,
    Khac(String),
}

impl LoiQuet {
    /// Câu báo cho người dùng.
    pub fn chu(&self) -> String {
        match self {
            LoiQuet::KhongCoDsm if cfg!(windows) => "Chưa cài trình điều khiển TWAIN (TWAINDSM.dll).".into(),
            LoiQuet::KhongCoDsm => "Chưa có SANE. Cài bằng: brew install sane-backends".into(),
            LoiQuet::KhongThayMay => "Không thấy máy quét. Kiểm tra cáp USB và nguồn.".into(),
            LoiQuet::NapChong => "Nạp chồng: hai tờ giấy dính nhau.".into(),
            LoiQuet::KetGiay => "Kẹt giấy.".into(),
            LoiQuet::HetGiay => "Hết giấy trong khay.".into(),
            LoiQuet::MatKetNoi => "Mất kết nối với máy quét.".into(),
            LoiQuet::Treo => "Máy quét không phản hồi.".into(),
            LoiQuet::Khac(s) => s.clone(),
        }
    }
}

/// Một dòng sự kiện tiến trình con in ra stdout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "s", rename_all = "snake_case")]
pub enum SuKienQuet {
    ThietBi { thiet_bi: ThietBi },
    Trang { duong_dan: PathBuf, mat: MatTrang, dpi: u32, rong: u32, cao: u32 },
    CanhBao { chu: String },
    Loi { loi: LoiQuet },
    Xong,
}

/// Lệnh chạy tiến trình con: chương trình, đối số, biến môi trường.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LenhCon {
    pub chuong_trinh: PathBuf,
    pub doi_so: Vec<String>,
    pub moi_truong: Vec<(String, String)>,
}

impl LenhCon {
    pub fn thanh_command(&self) -> Command {
        let mut c = Command::new(&self.chuong_trinh);
        c.args(&self.doi_so);
        c.envs(self.moi_truong.iter().map(|(k, v)| (k, v)));
        c
    }
}

/// Backend máy quét: liệt kê máy, dựng lệnh tiến trình con, đọc dòng stdout của con thành sự kiện.
pub trait MayQuet: Send + Sync {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet>;
    /// Lệnh quét một lần nạp giấy, ảnh ghi vào `thu_muc` là `p%06d.jpg` đánh số từ `so_dau`.
    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet>;
    /// Kiểm tra thật máy `tb` có mở được không (mở phiên với driver rồi đóng sạch), không quét giấy.
    /// Mặc định: máy còn trong danh sách liệt kê. Chạy lâu được, gọi ở luồng nền.
    fn kiem_tra_ket_noi(&self, tb: &ThietBi) -> Result<(), LoiQuet> {
        if self.liet_ke()?.iter().any(|t| t.ma == tb.ma) { Ok(()) } else { Err(LoiQuet::KhongThayMay) }
    }
    /// Máy `tb` có quét hai mặt không. `None` = backend chưa biết (giao diện coi như có).
    fn ho_tro_hai_mat(&self, _tb: &ThietBi) -> Option<bool> {
        None
    }
    /// Khổ giấy lớn nhất (rộng, cao) theo mm mà máy `tb` quét được. `None` = backend chưa biết (giao diện coi như đủ).
    fn kho_toi_da_mm(&self, _tb: &ThietBi) -> Option<(f32, f32)> {
        None
    }
    /// Dòng stdout của con → sự kiện; dòng không nhận ra → `None`.
    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet>;
    /// Con thoát với mã lỗi mà không tự in `xong` / `loi`: backend dịch mã thoát và stderr thành sự kiện kết thúc.
    /// `None` → bộ chạy dùng nguyên văn stderr.
    fn ket_thuc_tu_thoat(&self, _ma: Option<i32>, _stderr: &str) -> Option<SuKienQuet> {
        None
    }
}

/// Chạy `lenh` và gom các dòng stdout tới khi `het(dong)` đúng hoặc ống đóng. Quá `han` thì kill và báo `Treo`.
/// Dùng cho lệnh ngắn (liệt kê máy, hỏi khả năng), không dùng để quét.
pub fn chay_gom_dong(mut lenh: Command, han: std::time::Duration, het: impl Fn(&str) -> bool) -> Result<Vec<String>, LoiQuet> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Instant;

    lenh.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: không bật cửa sổ console đen
        lenh.creation_flags(0x0800_0000);
    }
    let mut con = lenh.spawn().map_err(|e| LoiQuet::Khac(format!("không chạy được tiến trình quét: {e}")))?;
    let Some(stdout) = con.stdout.take() else {
        let _ = con.kill();
        return Err(LoiQuet::Khac("không đọc được đầu ra của tiến trình quét".into()));
    };
    let (gui, nhan) = channel::<String>();
    std::thread::spawn(move || {
        for d in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            if gui.send(String::from_utf8_lossy(&d).into_owned()).is_err() {
                break;
            }
        }
    });
    let het_gio = Instant::now() + han;
    let mut dong = Vec::new();
    let ket_qua = loop {
        match nhan.recv_timeout(het_gio.saturating_duration_since(Instant::now())) {
            Ok(d) => {
                let xong = het(&d);
                dong.push(d);
                if xong {
                    break Ok(dong);
                }
            }
            Err(RecvTimeoutError::Timeout) => break Err(LoiQuet::Treo),
            Err(RecvTimeoutError::Disconnected) => break Ok(dong),
        }
    };
    let _ = con.kill();
    let _ = con.wait();
    ket_qua
}

/// Tên file ảnh trang theo số thứ tự trong lô.
pub fn ten_tep_trang(so: u32) -> String {
    format!("p{so:06}.jpg")
}

/// Số thứ tự trong tên file `p%06d.jpg`; tên khác → `None`.
pub fn so_tu_ten_tep(ten: &str) -> Option<u32> {
    let so = ten.strip_prefix('p')?.strip_suffix(".jpg")?;
    if so.len() < 6 || !so.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    so.parse().ok()
}

/// Rộng × cao (điểm ảnh) đọc từ phần đầu file JPEG (đoạn SOFn), không giải mã ảnh. Không phải JPEG hợp lệ → `None`.
pub fn doc_kich_thuoc_jpeg(tep: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    // Phần đầu đủ chứa các đoạn APPn/EXIF thường gặp trước SOF
    let mut dau = Vec::new();
    std::fs::File::open(tep).ok()?.take(256 * 1024).read_to_end(&mut dau).ok()?;
    kich_thuoc_tu_byte(&dau)
}

fn kich_thuoc_tu_byte(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xff {
            return None;
        }
        let ma = b[i + 1];
        // Byte đệm 0xff liên tiếp
        if ma == 0xff {
            i += 1;
            continue;
        }
        // Đoạn không có độ dài: TEM, RSTn, SOI
        if ma == 0x01 || (0xd0..=0xd8).contains(&ma) {
            i += 2;
            continue;
        }
        let dai = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        // SOF0..SOF15 trừ DHT (c4), JPG (c8), DAC (cc)
        if (0xc0..=0xcf).contains(&ma) && !matches!(ma, 0xc4 | 0xc8 | 0xcc) {
            let d = b.get(i + 4..i + 9)?;
            let (cao, rong) = (u16::from_be_bytes([d[1], d[2]]) as u32, u16::from_be_bytes([d[3], d[4]]) as u32);
            return (rong > 0 && cao > 0).then_some((rong, cao));
        }
        if ma == 0xda || dai < 2 {
            return None;
        }
        i += 2 + dai;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_tep_hai_chieu() {
        assert_eq!(ten_tep_trang(12), "p000012.jpg");
        assert_eq!(so_tu_ten_tep("p000012.jpg"), Some(12));
        assert_eq!(so_tu_ten_tep("p12.jpg"), None);
        assert_eq!(so_tu_ten_tep("x000012.jpg"), None);
        assert_eq!(so_tu_ten_tep("p000012.jpg.tmp"), None);
        assert_eq!(so_tu_ten_tep("p00a012.jpg"), None);
    }

    #[test]
    fn kich_thuoc_jpeg_tu_dau_file_va_tu_choi_file_khac() {
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 80).encode(&vec![200u8; 30 * 20], 30, 20, jpeg_encoder::ColorType::Luma).unwrap();
        assert_eq!(kich_thuoc_tu_byte(&jpeg), Some((30, 20)));
        assert_eq!(kich_thuoc_tu_byte(b"GIF89a....."), None);
        assert_eq!(kich_thuoc_tu_byte(&jpeg[..6]), None);
        assert_eq!(doc_kich_thuoc_jpeg(Path::new("/khong/co/file.jpg")), None);
    }
}
