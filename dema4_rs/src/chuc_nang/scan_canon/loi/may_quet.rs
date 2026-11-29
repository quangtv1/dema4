//! Kiểu dữ liệu chung và trait backend máy quét.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mau {
    Mau,
    Xam,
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

/// Tham số một lần nạp giấy, gửi cho tiến trình con.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CauHinhQuet {
    pub dpi: u32,
    pub mau: Mau,
    pub mat: Mat,
    pub jpeg_q: u8,
    pub nghieng: bool,
    pub tu_kho: bool,
    pub trung_nap: bool,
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
            LoiQuet::KhongCoDsm => "Chưa cài trình điều khiển TWAIN (TWAINDSM.dll).".into(),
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
    /// Dòng stdout của con → sự kiện; dòng không nhận ra → `None`.
    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet>;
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
}
