//! Luồng nền quản lý "Máy này làm máy chủ": nhận lệnh (tải/cài gói, bật, tắt) và giữ trạng thái cho giao diện đọc
//! mỗi khung hình. Mọi việc chậm (tải, giải nén, chờ tiến trình lên) chạy ở đây, giao diện không đứng hình.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::may_chu_noi_bo::{self as mc, CauHinhMayChu, DangChay, ThuMuc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrangThai {
    ChuaCai,
    DangTai { da: u64, tong: Option<u64> },
    DangGiaiNen { da: u64, tong: u64 },
    /// Đã cài, đang tắt.
    DaCai { phien_ban: String },
    DangKhoiDong { phien_ban: String },
    DangDung,
    DangChay { phien_ban: String, cong: u16 },
    Loi { phien_ban: Option<String>, loi: String },
}

impl TrangThai {
    pub(crate) fn dang_ban(&self) -> bool {
        matches!(self, Self::DangTai { .. } | Self::DangGiaiNen { .. } | Self::DangKhoiDong { .. } | Self::DangDung)
    }
    pub(crate) fn da_cai(&self) -> bool {
        match self {
            Self::DaCai { .. } | Self::DangKhoiDong { .. } | Self::DangChay { .. } => true,
            Self::Loi { phien_ban, .. } => phien_ban.is_some(),
            _ => false,
        }
    }
    pub(crate) fn dang_chay(&self) -> Option<u16> {
        if let Self::DangChay { cong, .. } = self {
            Some(*cong)
        } else {
            None
        }
    }
}

enum Lenh {
    TaiVaCai(String),
    CaiTuFile(PathBuf),
    BatDau,
    Dung,
}

type DanhThuc = Arc<dyn Fn() + Send + Sync>;

pub(crate) struct QuanLyMayChu {
    td: ThuMuc,
    tt: Arc<Mutex<TrangThai>>,
    gui: Option<Sender<Lenh>>,
}

impl QuanLyMayChu {
    pub(crate) fn moi(td: ThuMuc) -> Self {
        let tt = match mc::phien_ban_da_cai(&td) {
            Some(phien_ban) => TrangThai::DaCai { phien_ban },
            None => TrangThai::ChuaCai,
        };
        Self { td, tt: Arc::new(Mutex::new(tt)), gui: None }
    }

    pub(crate) fn thu_muc(&self) -> &ThuMuc {
        &self.td
    }

    pub(crate) fn trang_thai(&self) -> TrangThai {
        self.tt.lock().map(|t| t.clone()).unwrap_or(TrangThai::ChuaCai)
    }

    /// Cấu hình máy chủ (cổng, tài khoản quản trị ban đầu…) — sinh lần đầu nếu chưa có.
    pub(crate) fn cau_hinh(&self) -> CauHinhMayChu {
        CauHinhMayChu::doc_hoac_tao(&self.td)
    }

    pub(crate) fn tai_va_cai(&mut self, url: String, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::TaiVaCai(url), danh_thuc);
    }
    pub(crate) fn cai_tu_file(&mut self, p: PathBuf, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::CaiTuFile(p), danh_thuc);
    }
    pub(crate) fn bat_dau(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::BatDau, danh_thuc);
    }
    pub(crate) fn dung(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::Dung, danh_thuc);
    }

    fn gui_lenh(&mut self, l: Lenh, danh_thuc: DanhThuc) {
        let gui = self.gui.get_or_insert_with(|| {
            let (gui, nhan) = mpsc::channel();
            let (td, tt) = (self.td.clone(), Arc::clone(&self.tt));
            std::thread::Builder::new().name("may-chu-nhap-lieu".into()).spawn(move || vong_lap(&td, &tt, &nhan, &danh_thuc)).ok();
            gui
        });
        let _ = gui.send(l);
    }
}

fn dat(tt: &Mutex<TrangThai>, moi: TrangThai, danh_thuc: &DanhThuc) {
    if let Ok(mut t) = tt.lock() {
        *t = moi;
    }
    danh_thuc();
}

fn vong_lap(td: &ThuMuc, tt: &Mutex<TrangThai>, nhan: &Receiver<Lenh>, danh_thuc: &DanhThuc) {
    let mut dang: Option<DangChay> = None;
    loop {
        match nhan.recv_timeout(Duration::from_secs(1)) {
            Ok(l) => xu_ly(l, td, tt, &mut dang, danh_thuc),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return, // giao diện đã huỷ: `dang` drop → dừng máy chủ
        }
        // Tiến trình con chết giữa chừng → báo lỗi, dừng nốt phần còn lại
        if let Some(loi) = dang.as_mut().and_then(DangChay::tien_trinh_da_thoat) {
            dang = None;
            dat(tt, TrangThai::Loi { phien_ban: mc::phien_ban_da_cai(td), loi: format!("{loi} — xem nhật ký trong thư mục máy chủ") }, danh_thuc);
        }
    }
}

fn xu_ly(l: Lenh, td: &ThuMuc, tt: &Mutex<TrangThai>, dang: &mut Option<DangChay>, danh_thuc: &DanhThuc) {
    match l {
        Lenh::BatDau => bat(td, tt, dang, danh_thuc),
        Lenh::Dung => {
            if dang.is_some() {
                dat(tt, TrangThai::DangDung, danh_thuc);
            }
            *dang = None;
            dat(tt, sau_khi_tat(td), danh_thuc);
        }
        Lenh::TaiVaCai(url) => {
            let dang_chay = dang.take().is_some();
            let zip = td.0.join("tai_ve").join(mc::TEN_GOI);
            let kq = mc::tai_goi(&url, &zip, &|da, tong| dat(tt, TrangThai::DangTai { da, tong }, danh_thuc))
                .and_then(|()| cai(td, &zip, tt, danh_thuc));
            let _ = std::fs::remove_file(&zip);
            ket_thuc_cai(kq, td, tt, dang, dang_chay, danh_thuc);
        }
        Lenh::CaiTuFile(p) => {
            let dang_chay = dang.take().is_some();
            let kq = cai(td, &p, tt, danh_thuc);
            ket_thuc_cai(kq, td, tt, dang, dang_chay, danh_thuc);
        }
    }
}

fn cai(td: &ThuMuc, zip: &std::path::Path, tt: &Mutex<TrangThai>, danh_thuc: &DanhThuc) -> Result<String, String> {
    dat(tt, TrangThai::DangGiaiNen { da: 0, tong: 0 }, danh_thuc);
    mc::cai_tu_zip(td, zip, &|da, tong| dat(tt, TrangThai::DangGiaiNen { da, tong }, danh_thuc))
}

fn ket_thuc_cai(kq: Result<String, String>, td: &ThuMuc, tt: &Mutex<TrangThai>, dang: &mut Option<DangChay>, bat_lai: bool, danh_thuc: &DanhThuc) {
    match kq {
        Ok(_) if bat_lai => bat(td, tt, dang, danh_thuc),
        Ok(phien_ban) => dat(tt, TrangThai::DaCai { phien_ban }, danh_thuc),
        Err(loi) => dat(tt, TrangThai::Loi { phien_ban: mc::phien_ban_da_cai(td), loi }, danh_thuc),
    }
}

fn bat(td: &ThuMuc, tt: &Mutex<TrangThai>, dang: &mut Option<DangChay>, danh_thuc: &DanhThuc) {
    if dang.is_some() {
        return;
    }
    let Some(phien_ban) = mc::phien_ban_da_cai(td) else {
        dat(tt, TrangThai::ChuaCai, danh_thuc);
        return;
    };
    dat(tt, TrangThai::DangKhoiDong { phien_ban: phien_ban.clone() }, danh_thuc);
    let cd = CauHinhMayChu::doc_hoac_tao(td);
    match mc::khoi_dong(td, &cd) {
        Ok(d) => {
            let cong = d.cong_web;
            *dang = Some(d);
            dat(tt, TrangThai::DangChay { phien_ban, cong }, danh_thuc);
        }
        Err(loi) => dat(tt, TrangThai::Loi { phien_ban: Some(phien_ban), loi }, danh_thuc),
    }
}

fn sau_khi_tat(td: &ThuMuc) -> TrangThai {
    match mc::phien_ban_da_cai(td) {
        Some(phien_ban) => TrangThai::DaCai { phien_ban },
        None => TrangThai::ChuaCai,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cai_tu_file_hong_bao_loi_khong_treo() {
        let td = ThuMuc(std::env::temp_dir().join(format!("dema4_quanly_{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&td.0);
        std::fs::create_dir_all(&td.0).unwrap();
        let z = td.0.join("rac.zip");
        std::fs::write(&z, b"khong phai zip").unwrap();
        let mut ql = QuanLyMayChu::moi(td.clone());
        assert_eq!(ql.trang_thai(), TrangThai::ChuaCai);
        ql.cai_tu_file(z, Arc::new(|| {}));
        let bat_dau = std::time::Instant::now();
        loop {
            if let TrangThai::Loi { loi, phien_ban } = ql.trang_thai() {
                assert!(loi.contains("zip"), "{loi}");
                assert!(phien_ban.is_none());
                break;
            }
            assert!(bat_dau.elapsed() < Duration::from_secs(10), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(20));
        }
        // Bật khi chưa cài → về Chưa cài, không lỗi
        ql.bat_dau(Arc::new(|| {}));
        let bat_dau = std::time::Instant::now();
        while ql.trang_thai() != TrangThai::ChuaCai {
            assert!(bat_dau.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&td.0);
    }
}
