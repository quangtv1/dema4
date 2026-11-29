//! Backend TWAIN: lệnh tiến trình con và đọc dòng sự kiện (chưa có).

use std::path::Path;

use crate::chuc_nang::scan_canon::loi::may_quet::{CauHinhQuet, LenhCon, LoiQuet, MayQuet, SuKienQuet, ThietBi};

pub(crate) struct MayQuetTwain;

impl MayQuet for MayQuetTwain {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        Err(LoiQuet::Khac("chưa có".into()))
    }
    fn lenh_con(&self, _tb: &ThietBi, _ch: &CauHinhQuet, _thu_muc: &Path, _so_dau: u32) -> Result<LenhCon, LoiQuet> {
        Err(LoiQuet::Khac("chưa có".into()))
    }
    fn doc_dong(&self, _dong: &str) -> Option<SuKienQuet> {
        None
    }
}
