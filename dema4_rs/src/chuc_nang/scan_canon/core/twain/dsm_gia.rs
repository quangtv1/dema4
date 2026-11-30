//! DSM + DS giả cho test: mô phỏng đúng các trạng thái TWAIN và báo `SEQERROR` khi bị gọi sai thứ tự.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::ffi::*;
use super::may_trang_thai::{Cap, DuLieu, Dsm, GiaTri, SuKienDs};

/// Một lời gọi đã ghi lại: (DAT, MSG, mã CAP nếu là DAT_CAPABILITY).
pub type LoiGoi = (u16, u16, u16);

pub struct DsmGia {
    pub nhat_ky: Vec<LoiGoi>,
    pub cap_dat: Vec<(u16, GiaTri)>,
    /// Trạng thái TWAIN hiện tại của DSM giả (1, 3, 4, 5, 6, 7).
    pub trang_thai: u8,
    /// Đã có lời gọi sai trạng thái.
    pub sai_thu_tu: bool,
    pub may: Vec<String>,
    pub cap_khong_ho_tro: Vec<u16>,
    /// Số ảnh sẵn có trong khay (đã tính cả hai mặt).
    pub so_anh: u32,
    /// Ảnh thứ k (từ 1) bị lỗi khi truyền, kèm TWCC.
    pub loi_o_anh: Option<(u32, u16)>,
    pub ho_tro_stopfeeder: bool,
    /// Đặt cờ dừng sau khi truyền xong ảnh thứ k.
    pub dung_sau: Option<(Arc<AtomicBool>, u32)>,
    /// DS không bao giờ báo XFERREADY.
    pub im_lang: bool,
    /// Kích thước IMAGEINFO trả về; `None` → IMAGEINFO thất bại.
    pub kich_thuoc: Option<(u32, u32)>,
    sk: VecDeque<SuKienDs>,
    con_tro_may: usize,
    tong: u32,
    da_truyen: u32,
    tep: Option<PathBuf>,
}

impl DsmGia {
    pub fn moi(so_anh: u32) -> Self {
        Self {
            nhat_ky: Vec::new(),
            cap_dat: Vec::new(),
            trang_thai: 1,
            sai_thu_tu: false,
            may: vec!["DR-G1130".into()],
            cap_khong_ho_tro: Vec::new(),
            so_anh,
            loi_o_anh: None,
            ho_tro_stopfeeder: true,
            dung_sau: None,
            im_lang: false,
            kich_thuoc: Some((827, 1169)),
            sk: VecDeque::new(),
            con_tro_may: 0,
            tong: so_anh,
            da_truyen: 0,
            tep: None,
        }
    }

    /// Các lời gọi (DAT, MSG) không phải CAP, theo thứ tự.
    pub fn khung_lenh(&self) -> Vec<(u16, u16)> {
        self.nhat_ky.iter().filter(|(d, _, _)| *d != DAT_CAPABILITY).map(|&(d, m, _)| (d, m)).collect()
    }

    /// Vị trí lời gọi CAP `ma` (MSG_SET) đầu tiên trong nhật ký.
    pub fn vi_tri_cap(&self, ma: u16) -> Option<usize> {
        self.nhat_ky.iter().position(|&(d, m, c)| d == DAT_CAPABILITY && m == MSG_SET && c == ma)
    }

    fn can(&mut self, ok: bool) -> Result<(), (u16, Option<u16>)> {
        if ok {
            Ok(())
        } else {
            self.sai_thu_tu = true;
            Err((TWRC_FAILURE, Some(TWCC_SEQERROR)))
        }
    }

    fn xu_ly(&mut self, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> Result<u16, (u16, Option<u16>)> {
        match (dat, msg, du_lieu) {
            (DAT_PARENT, MSG_OPENDSM, _) => {
                self.can(self.trang_thai == 1)?;
                self.trang_thai = 3;
            }
            (DAT_PARENT, MSG_CLOSEDSM, _) => {
                self.can(self.trang_thai == 3)?;
                self.trang_thai = 1;
            }
            (DAT_IDENTITY, MSG_GETFIRST | MSG_GETNEXT, DuLieu::DinhDanh(d)) => {
                self.can(self.trang_thai == 3)?;
                if msg == MSG_GETFIRST {
                    self.con_tro_may = 0;
                }
                let thu_tu = self.con_tro_may;
                self.con_tro_may += 1;
                match self.may.get(thu_tu) {
                    Some(t) => d.ten = t.clone(),
                    None => return Ok(TWRC_ENDOFLIST),
                }
            }
            (DAT_IDENTITY, MSG_OPENDS, DuLieu::DinhDanh(d)) => {
                self.can(self.trang_thai == 3)?;
                if !self.may.contains(&d.ten) {
                    return Err((TWRC_FAILURE, Some(TWCC_NODS)));
                }
                self.trang_thai = 4;
            }
            (DAT_IDENTITY, MSG_CLOSEDS, _) => {
                self.can(self.trang_thai == 4)?;
                self.trang_thai = 3;
            }
            (DAT_CAPABILITY, MSG_SET, DuLieu::Cap(c)) => {
                self.can(self.trang_thai == 4)?;
                if self.cap_khong_ho_tro.contains(&c.ma) {
                    return Err((TWRC_FAILURE, Some(TWCC_CAPUNSUPPORTED)));
                }
                self.cap_dat.push((c.ma, c.gia_tri));
            }
            (DAT_CAPABILITY, MSG_GETCURRENT, DuLieu::Cap(c)) => {
                self.can(self.trang_thai == 4)?;
                if c.ma == CAP_FEEDERLOADED {
                    c.gia_tri = GiaTri::Bool(self.so_anh > 0);
                }
            }
            (DAT_USERINTERFACE, MSG_ENABLEDS, DuLieu::GiaoDien { hien }) => {
                self.can(self.trang_thai == 4 && !hien)?;
                self.trang_thai = 5;
                if self.so_anh > 0 && !self.im_lang {
                    self.sk.push_back(SuKienDs::XferReady);
                }
            }
            (DAT_USERINTERFACE, MSG_DISABLEDS, _) => {
                self.can(self.trang_thai == 5)?;
                self.trang_thai = 4;
            }
            (DAT_SETUPFILEXFER, MSG_SET, DuLieu::TepXfer { duong_dan, dinh_dang }) => {
                self.can(self.trang_thai == 6 && dinh_dang == TWFF_JFIF)?;
                self.tep = Some(duong_dan.to_path_buf());
            }
            (DAT_IMAGEFILEXFER, MSG_GET, _) => {
                self.can(self.trang_thai == 6)?;
                let k = self.da_truyen + 1;
                if let Some((o, cc)) = self.loi_o_anh {
                    if o == k {
                        return Err((TWRC_FAILURE, Some(cc)));
                    }
                }
                let Some(tep) = self.tep.clone() else { return Err((TWRC_FAILURE, Some(TWCC_FILEWRITEERROR))) };
                let mut jpeg = Vec::new();
                let _ = jpeg_encoder::Encoder::new(&mut jpeg, 80).encode(&[200u8; 40 * 30], 40, 30, jpeg_encoder::ColorType::Luma);
                if std::fs::write(&tep, jpeg).is_err() {
                    return Err((TWRC_FAILURE, Some(TWCC_FILEWRITEERROR)));
                }
                self.da_truyen = k;
                self.trang_thai = 7;
                if let Some((co, sau)) = &self.dung_sau {
                    if *sau == k {
                        co.store(true, Ordering::SeqCst);
                    }
                }
                return Ok(TWRC_XFERDONE);
            }
            (DAT_IMAGEINFO, MSG_GET, DuLieu::ThongTinAnh(t)) => {
                self.can(self.trang_thai == 6 || self.trang_thai == 7)?;
                let Some((r, c)) = self.kich_thuoc else { return Err((TWRC_FAILURE, Some(TWCC_SEQERROR))) };
                (t.rong, t.cao, t.dpi) = (r, c, 300);
            }
            (DAT_PENDINGXFERS, MSG_ENDXFER, DuLieu::Cho(n)) => {
                self.can(self.trang_thai == 6 || self.trang_thai == 7)?;
                *n = (self.tong - self.da_truyen) as u16;
                if *n == 0 {
                    self.trang_thai = 5;
                } else {
                    self.trang_thai = 6;
                }
            }
            (DAT_PENDINGXFERS, MSG_STOPFEEDER, DuLieu::Cho(n)) => {
                self.can(self.trang_thai == 6 || self.trang_thai == 7)?;
                if !self.ho_tro_stopfeeder {
                    return Err((TWRC_FAILURE, Some(TWCC_CAPUNSUPPORTED)));
                }
                // Ảnh đã sẵn sàng (trạng thái 6) vẫn được nhận; không nạp thêm tờ nào
                self.tong = self.da_truyen + u32::from(self.trang_thai == 6);
                *n = (self.tong - self.da_truyen) as u16;
            }
            (DAT_PENDINGXFERS, MSG_RESET, DuLieu::Cho(n)) => {
                self.can(self.trang_thai == 6)?;
                self.trang_thai = 5;
                *n = 0;
            }
            _ => {
                self.sai_thu_tu = true;
                return Err((TWRC_FAILURE, Some(TWCC_SEQERROR)));
            }
        }
        Ok(TWRC_SUCCESS)
    }
}

impl Dsm for DsmGia {
    fn goi(&mut self, _dg: u32, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16, Option<u16>) {
        let ma_cap = if let DuLieu::Cap(Cap { ma, .. }) = &du_lieu { *ma } else { 0 };
        self.nhat_ky.push((dat, msg, ma_cap));
        match self.xu_ly(dat, msg, du_lieu) {
            Ok(rc) => (rc, None),
            Err(e) => e,
        }
    }

    fn cho_su_kien(&mut self, _het_han: Duration) -> Option<SuKienDs> {
        let sk = self.sk.pop_front();
        // DS báo XFERREADY thì đã sang trạng thái 6
        if sk == Some(SuKienDs::XferReady) && self.trang_thai == 5 {
            self.trang_thai = 6;
        }
        sk
    }
}
