//! Luồng nền quản lý "Máy này làm máy chủ" (Docker): nhận lệnh (cài đặt / cập nhật, bật, tắt, mở Docker Desktop,
//! xem nhật ký) và giữ trạng thái cho giao diện đọc mỗi khung hình. Mọi việc chậm (tải mã nguồn, dựng image, chờ
//! máy chủ lên) chạy ở đây, giao diện không đứng hình. Máy chủ chạy độc lập với dema4: luồng này chỉ điều khiển và
//! định kỳ hỏi Docker xem máy chủ còn chạy không. Đóng dema4 không tắt máy chủ.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::may_chu_noi_bo::{self as mc, CauHinhMayChu, Docker, ThuMuc, TinhTrangDocker};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrangThai {
    /// Đang hỏi Docker trạng thái máy chủ.
    DangKiemTra,
    /// Chưa tải mã nguồn máy chủ.
    ChuaCai,
    /// Máy chưa cài Docker Desktop.
    KhongCoDocker,
    /// Docker Desktop chưa chạy.
    DockerChuaChay { phien_ban: Option<String> },
    DangMoDocker,
    DangTai { da: u64, tong: Option<u64> },
    /// Đang `docker compose up` (dựng image, tạo container) hoặc chờ máy chủ sẵn sàng; `dong` = dòng tiến độ mới nhất.
    DangBat { phien_ban: String, dong: String },
    DangDung,
    /// Đang chuyển thư mục máy chủ sang chỗ khác; `dong` = việc đang làm.
    DangChuyen { dong: String },
    /// Đã cài, máy chủ đang tắt.
    DaCai { phien_ban: String },
    /// Container backend đang chạy nhưng web chưa trả lời được (đang khởi động hoặc lỗi).
    ChuaSanSang { phien_ban: String, ly_do: String },
    DangChay { phien_ban: String, cong: u16 },
    Loi { phien_ban: Option<String>, loi: String },
}

impl TrangThai {
    /// Đang làm một việc: các nút điều khiển khoá lại.
    pub(crate) fn dang_ban(&self) -> bool {
        matches!(self, Self::DangKiemTra | Self::DangMoDocker | Self::DangTai { .. } | Self::DangBat { .. } | Self::DangDung | Self::DangChuyen { .. })
    }
    pub(crate) fn da_cai(&self) -> bool {
        match self {
            Self::DaCai { .. } | Self::DangBat { .. } | Self::DangChay { .. } | Self::ChuaSanSang { .. } => true,
            Self::Loi { phien_ban, .. } | Self::DockerChuaChay { phien_ban } => phien_ban.is_some(),
            _ => false,
        }
    }
    /// Web của máy chủ đang trả lời: cổng web.
    pub(crate) fn dang_chay(&self) -> Option<u16> {
        if let Self::DangChay { cong, .. } = self {
            Some(*cong)
        } else {
            None
        }
    }
    /// Container đang chạy (kể cả khi web chưa sẵn sàng): có thể bấm Tắt.
    pub(crate) fn container_dang_chay(&self) -> bool {
        matches!(self, Self::DangChay { .. } | Self::ChuaSanSang { .. })
    }
    /// Bao lâu hỏi lại Docker một lần khi rảnh; `None` = chỉ hỏi khi người dùng bấm.
    fn chu_ky_kiem_tra(&self) -> Option<Duration> {
        match self {
            Self::ChuaSanSang { .. } | Self::DockerChuaChay { .. } => Some(Duration::from_secs(5)),
            Self::DaCai { .. } | Self::DangChay { .. } | Self::KhongCoDocker => Some(Duration::from_secs(20)),
            _ => None,
        }
    }
}

enum Lenh {
    KiemTra,
    /// Tải mã nguồn mới nhất (cài lần đầu hoặc cập nhật) rồi dựng + chạy.
    CaiDat,
    BatDau,
    Dung,
    MoDocker,
    XemNhatKy,
    /// Chuyển thư mục máy chủ sang thư mục người dùng chọn.
    DoiThuMuc(PathBuf),
}

type DanhThuc = Arc<dyn Fn() + Send + Sync>;

pub(crate) struct QuanLyMayChu {
    /// Thư mục máy chủ; luồng nền đổi khi chuyển thư mục.
    td: Arc<Mutex<ThuMuc>>,
    dk: Docker,
    tt: Arc<Mutex<TrangThai>>,
    gui: Option<Sender<Lenh>>,
}

impl QuanLyMayChu {
    pub(crate) fn moi(td: ThuMuc) -> Self {
        Self::moi_voi(td, Docker::tim())
    }

    pub(crate) fn moi_voi(td: ThuMuc, dk: Docker) -> Self {
        // Đã cài thì chưa biết máy chủ chạy hay tắt cho tới khi hỏi Docker
        let tt = if mc::phien_ban_da_cai(&td).is_some() { TrangThai::DangKiemTra } else { TrangThai::ChuaCai };
        Self { td: Arc::new(Mutex::new(td)), dk, tt: Arc::new(Mutex::new(tt)), gui: None }
    }

    pub(crate) fn thu_muc(&self) -> ThuMuc {
        doc_td(&self.td)
    }

    pub(crate) fn trang_thai(&self) -> TrangThai {
        self.tt.lock().map(|t| t.clone()).unwrap_or(TrangThai::ChuaCai)
    }

    /// Luồng nền đã chạy (đã hỏi Docker ít nhất một lần).
    pub(crate) fn da_khoi_dong(&self) -> bool {
        self.gui.is_some()
    }

    /// Cấu hình máy chủ (cổng, tài khoản quản trị ban đầu, nguồn mã…), sinh lần đầu nếu chưa có.
    pub(crate) fn cau_hinh(&self) -> CauHinhMayChu {
        CauHinhMayChu::doc_hoac_tao(&self.thu_muc())
    }

    pub(crate) fn kiem_tra(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::KiemTra, danh_thuc);
    }
    pub(crate) fn cai_dat(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::CaiDat, danh_thuc);
    }
    pub(crate) fn bat_dau(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::BatDau, danh_thuc);
    }
    pub(crate) fn dung(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::Dung, danh_thuc);
    }
    pub(crate) fn mo_docker(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::MoDocker, danh_thuc);
    }
    pub(crate) fn xem_nhat_ky(&mut self, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::XemNhatKy, danh_thuc);
    }
    /// Mở cửa sổ PowerShell để gõ lệnh `docker compose` của máy chủ (xem log, trạng thái…); `theo_doi_log` = chạy
    /// ngay lệnh xem log liên tục. Mở cửa sổ nhanh nên chạy luôn ở luồng giao diện.
    pub(crate) fn mo_terminal(&self, theo_doi_log: bool) -> Result<(), String> {
        let td = self.thu_muc();
        mc::mo_terminal(&self.dk, &td, &CauHinhMayChu::doc_hoac_tao(&td), theo_doi_log)
    }
    /// Chuyển thư mục máy chủ (tắt máy chủ nếu đang chạy, chuyển dữ liệu, rồi bật lại).
    pub(crate) fn doi_thu_muc(&mut self, chon: PathBuf, danh_thuc: DanhThuc) {
        self.gui_lenh(Lenh::DoiThuMuc(chon), danh_thuc);
    }

    fn gui_lenh(&mut self, l: Lenh, danh_thuc: DanhThuc) {
        let gui = self.gui.get_or_insert_with(|| {
            let (gui, nhan) = mpsc::channel();
            let (td, dk, tt) = (Arc::clone(&self.td), self.dk.clone(), Arc::clone(&self.tt));
            std::thread::Builder::new().name("may-chu-nhap-lieu".into()).spawn(move || vong_lap(&td, &dk, &tt, &nhan, &danh_thuc)).ok();
            gui
        });
        let _ = gui.send(l);
    }
}

fn dat(tt: &Mutex<TrangThai>, moi: TrangThai, danh_thuc: &DanhThuc) {
    if let Ok(mut t) = tt.lock() {
        if *t == moi {
            return;
        }
        *t = moi;
    }
    danh_thuc();
}

fn doc(tt: &Mutex<TrangThai>) -> TrangThai {
    tt.lock().map(|t| t.clone()).unwrap_or(TrangThai::ChuaCai)
}

fn doc_td(td: &Mutex<ThuMuc>) -> ThuMuc {
    match td.lock() {
        Ok(t) => t.clone(),
        Err(e) => e.into_inner().clone(),
    }
}

fn vong_lap(td: &Mutex<ThuMuc>, dk: &Docker, tt: &Mutex<TrangThai>, nhan: &Receiver<Lenh>, danh_thuc: &DanhThuc) {
    let mut lan_cuoi = Instant::now();
    loop {
        match nhan.recv_timeout(Duration::from_secs(1)) {
            Ok(l) => {
                xu_ly(l, td, dk, tt, danh_thuc);
                lan_cuoi = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {
                // Máy chủ chạy độc lập (người khác tắt Docker, máy chủ tự khởi động lại…): hỏi lại định kỳ
                if doc(tt).chu_ky_kiem_tra().is_some_and(|ck| lan_cuoi.elapsed() >= ck) {
                    dat(tt, kiem_tra(&doc_td(td), dk), danh_thuc);
                    lan_cuoi = Instant::now();
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Trạng thái thật của máy chủ theo Docker.
fn kiem_tra(td: &ThuMuc, dk: &Docker) -> TrangThai {
    let pb = mc::phien_ban_da_cai(td);
    match dk.tinh_trang() {
        TinhTrangDocker::KhongCo => return TrangThai::KhongCoDocker,
        TinhTrangDocker::ChuaChay => return TrangThai::DockerChuaChay { phien_ban: pb },
        TinhTrangDocker::SanSang => {}
    }
    let Some(phien_ban) = pb else { return TrangThai::ChuaCai };
    let cd = CauHinhMayChu::doc_hoac_tao(td);
    match mc::dich_vu_dang_chay(dk, td, &cd) {
        Err(loi) => TrangThai::Loi { phien_ban: Some(phien_ban), loi },
        Ok(ds) if !ds.iter().any(|d| d == "backend") => TrangThai::DaCai { phien_ban },
        Ok(_) => match super::may_chu::kiem_tra(&format!("http://127.0.0.1:{}", cd.cong())) {
            Ok(()) => TrangThai::DangChay { phien_ban, cong: cd.cong() },
            Err(ly_do) => TrangThai::ChuaSanSang { phien_ban, ly_do },
        },
    }
}

fn xu_ly(l: Lenh, td_chung: &Mutex<ThuMuc>, dk: &Docker, tt: &Mutex<TrangThai>, danh_thuc: &DanhThuc) {
    let td = &doc_td(td_chung);
    match l {
        Lenh::DoiThuMuc(chon) => doi_thu_muc(td_chung, td, &chon, dk, tt, danh_thuc),
        Lenh::KiemTra => dat(tt, kiem_tra(td, dk), danh_thuc),
        Lenh::MoDocker => {
            if dam_bao_docker(td, dk, tt, danh_thuc) {
                dat(tt, kiem_tra(td, dk), danh_thuc);
            }
        }
        Lenh::CaiDat => {
            if !dam_bao_docker(td, dk, tt, danh_thuc) {
                return;
            }
            let cd = CauHinhMayChu::doc_hoac_tao(td);
            dat(tt, TrangThai::DangTai { da: 0, tong: None }, danh_thuc);
            match mc::tai_nguon(td, &cd, &|da, tong| dat(tt, TrangThai::DangTai { da, tong }, danh_thuc)) {
                Ok(phien_ban) => bat(td, dk, &cd, phien_ban, true, tt, danh_thuc),
                Err(loi) => dat(tt, TrangThai::Loi { phien_ban: mc::phien_ban_da_cai(td), loi }, danh_thuc),
            }
        }
        Lenh::BatDau => {
            if !dam_bao_docker(td, dk, tt, danh_thuc) {
                return;
            }
            match mc::phien_ban_da_cai(td) {
                Some(phien_ban) => bat(td, dk, &CauHinhMayChu::doc_hoac_tao(td), phien_ban, false, tt, danh_thuc),
                None => dat(tt, TrangThai::ChuaCai, danh_thuc),
            }
        }
        Lenh::Dung => {
            dat(tt, TrangThai::DangDung, danh_thuc);
            let cd = CauHinhMayChu::doc_hoac_tao(td);
            match mc::dung(dk, td, &cd, &|_| {}) {
                Ok(()) => dat(tt, kiem_tra(td, dk), danh_thuc),
                Err(loi) => dat(tt, TrangThai::Loi { phien_ban: mc::phien_ban_da_cai(td), loi }, danh_thuc),
            }
        }
        Lenh::XemNhatKy => {
            let p = mc::xuat_nhat_ky(dk, td, &CauHinhMayChu::doc_hoac_tao(td));
            if p.is_file() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
            } else {
                let _ = std::fs::create_dir_all(td.nhat_ky());
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&td.nhat_ky());
            }
        }
    }
}

/// Chuyển thư mục máy chủ. Đã cài thì gỡ container trước (container giữ đường dẫn cũ; để nguyên thì Docker khởi
/// động lại sẽ ghi vào thư mục cũ), chuyển xong mà trước đó máy chủ đang chạy thì bật lại.
fn doi_thu_muc(td_chung: &Mutex<ThuMuc>, td: &ThuMuc, chon: &std::path::Path, dk: &Docker, tt: &Mutex<TrangThai>, danh_thuc: &DanhThuc) {
    let bao = |dong: &str| dat(tt, TrangThai::DangChuyen { dong: dong.chars().take(160).collect() }, danh_thuc);
    let phien_ban = mc::phien_ban_da_cai(td);
    if let Err(loi) = mc::dich_chuyen(td, chon) {
        dat(tt, TrangThai::Loi { phien_ban, loi }, danh_thuc);
        return;
    }
    let mut dang_chay = false;
    // Chưa cài Docker thì không có container nào giữ thư mục
    if phien_ban.is_some() && dk.tinh_trang() != TinhTrangDocker::KhongCo {
        if !dam_bao_docker(td, dk, tt, danh_thuc) {
            return;
        }
        let cd = CauHinhMayChu::doc_hoac_tao(td);
        dang_chay = mc::dich_vu_dang_chay(dk, td, &cd).is_ok_and(|ds| ds.iter().any(|d| d == "backend"));
        bao("Đang tắt và gỡ container máy chủ (dữ liệu giữ nguyên)…");
        if let Err(loi) = mc::go_container(dk, td, &cd, &|_| {}) {
            dat(tt, TrangThai::Loi { phien_ban, loi }, danh_thuc);
            return;
        }
    }
    bao("Đang chuyển thư mục máy chủ…");
    match mc::chuyen_thu_muc_may_nay(td, chon, &bao) {
        Ok(moi) => {
            if let Ok(mut t) = td_chung.lock() {
                *t = moi.clone();
            }
            match (dang_chay, mc::phien_ban_da_cai(&moi)) {
                (true, Some(pb)) => bat(&moi, dk, &CauHinhMayChu::doc_hoac_tao(&moi), pb, false, tt, danh_thuc),
                _ => dat(tt, kiem_tra(&moi, dk), danh_thuc),
            }
        }
        Err(loi) => dat(tt, TrangThai::Loi { phien_ban, loi }, danh_thuc),
    }
}

/// Docker sẵn sàng chưa; chưa chạy thì mở Docker Desktop và chờ. `false` = đã đặt trạng thái báo cho người dùng.
fn dam_bao_docker(td: &ThuMuc, dk: &Docker, tt: &Mutex<TrangThai>, danh_thuc: &DanhThuc) -> bool {
    match dk.tinh_trang() {
        TinhTrangDocker::SanSang => true,
        TinhTrangDocker::KhongCo => {
            dat(tt, TrangThai::KhongCoDocker, danh_thuc);
            false
        }
        TinhTrangDocker::ChuaChay => {
            dat(tt, TrangThai::DangMoDocker, danh_thuc);
            let phien_ban = mc::phien_ban_da_cai(td);
            if let Err(loi) = mc::mo_docker_desktop() {
                dat(tt, TrangThai::Loi { phien_ban, loi }, danh_thuc);
                return false;
            }
            if mc::cho_docker(dk) {
                return true;
            }
            let loi = "Docker Desktop chưa sẵn sàng sau 3 phút. Mở Docker Desktop xem có báo lỗi không (WSL 2, ảo hoá trong BIOS) rồi thử lại".into();
            dat(tt, TrangThai::Loi { phien_ban, loi }, danh_thuc);
            false
        }
    }
}

fn bat(td: &ThuMuc, dk: &Docker, cd: &CauHinhMayChu, phien_ban: String, dung_lai: bool, tt: &Mutex<TrangThai>, danh_thuc: &DanhThuc) {
    let dau = if dung_lai { "Đang dựng và chạy máy chủ (lần đầu có thể mất 10–20 phút)…" } else { "Đang bật máy chủ…" };
    dat(tt, TrangThai::DangBat { phien_ban: phien_ban.clone(), dong: dau.into() }, danh_thuc);
    let kq = mc::khoi_dong(dk, td, cd, dung_lai, &|dong| {
        let dong: String = dong.chars().take(160).collect();
        dat(tt, TrangThai::DangBat { phien_ban: phien_ban.clone(), dong }, danh_thuc);
    });
    match kq {
        Ok(cong) => dat(tt, TrangThai::DangChay { phien_ban, cong }, danh_thuc),
        Err(loi) => dat(tt, TrangThai::Loi { phien_ban: Some(phien_ban), loi }, danh_thuc),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cho(ql: &QuanLyMayChu, dk: impl Fn(&TrangThai) -> bool) -> TrangThai {
        let bat_dau = Instant::now();
        loop {
            let t = ql.trang_thai();
            if dk(&t) {
                return t;
            }
            assert!(bat_dau.elapsed() < Duration::from_secs(30), "quá thời gian chờ, trạng thái {t:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn khong_co_docker_thi_bao_can_cai_khong_treo() {
        let td = ThuMuc(std::env::temp_dir().join(format!("dema4_quanly_{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&td.0);
        let mut ql = QuanLyMayChu::moi_voi(td.clone(), Docker("khong-co-chuong-trinh-docker-nay.exe".into()));
        assert_eq!(ql.trang_thai(), TrangThai::ChuaCai);
        assert!(!ql.da_khoi_dong());
        ql.cai_dat(Arc::new(|| {}));
        assert!(ql.da_khoi_dong());
        assert_eq!(cho(&ql, |t| !t.dang_ban() && *t != TrangThai::ChuaCai), TrangThai::KhongCoDocker);
        // Bật / kiểm tra cũng vậy, không đụng mạng
        ql.bat_dau(Arc::new(|| {}));
        ql.kiem_tra(Arc::new(|| {}));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(cho(&ql, |t| !t.dang_ban()), TrangThai::KhongCoDocker);
        let _ = std::fs::remove_dir_all(&td.0);
    }

    #[test]
    fn trang_thai_phan_loai() {
        let pb = || "local-lan@abc1234".to_string();
        assert!(TrangThai::DangBat { phien_ban: pb(), dong: String::new() }.dang_ban());
        assert!(!TrangThai::KhongCoDocker.dang_ban());
        assert!(TrangThai::DockerChuaChay { phien_ban: Some(pb()) }.da_cai());
        assert!(!TrangThai::DockerChuaChay { phien_ban: None }.da_cai());
        let s = TrangThai::ChuaSanSang { phien_ban: pb(), ly_do: String::new() };
        assert!(s.container_dang_chay() && s.dang_chay().is_none());
        assert_eq!(TrangThai::DangChay { phien_ban: pb(), cong: 3000 }.dang_chay(), Some(3000));
        assert!(TrangThai::Loi { phien_ban: None, loi: String::new() }.chu_ky_kiem_tra().is_none(), "lỗi giữ nguyên cho người dùng đọc");
    }
}
