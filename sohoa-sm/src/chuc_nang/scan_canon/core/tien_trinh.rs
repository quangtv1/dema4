//! Chạy tiến trình con quét và đưa trang về cho giao diện.
//! - `ChayTienTrinh`: spawn con, đọc từng dòng stdout thành `SuKienQuet`, gửi `dung`, kill khi treo.
//! - `PhienQuet`: thêm hàng đợi xử lý trang (giải JPEG, dò trắng, ảnh nhỏ) song song và báo `SuKien` cho giao diện.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::giao_thuc::LENH_DUNG;
use super::may_quet::{so_tu_ten_tep, CauHinhQuet, LoiQuet, MatTrang, Mau, MayQuet, SuKienQuet, ThietBi};
use super::trang::{nhi_phan_hoa_tep, xu_ly_trang, KetQuaTrang, NguongTrang};

/// Không có sự kiện nào trong chừng này khi đang nạp thì coi là treo.
pub const HET_GIO_IM_LANG: Duration = Duration::from_secs(60);
/// Sau `dung` con chưa thoát trong chừng này thì kill.
pub const HET_GIO_DUNG: Duration = Duration::from_secs(10);
const NHIP: Duration = Duration::from_millis(20);
/// Giữ tối đa chừng này byte cuối của stderr để kèm vào thông báo lỗi.
const STDERR_TOI_DA: usize = 2048;

#[derive(Debug, Clone, Copy)]
pub struct HanCho {
    pub im_lang: Duration,
    pub dung: Duration,
}

impl Default for HanCho {
    fn default() -> Self {
        Self { im_lang: HET_GIO_IM_LANG, dung: HET_GIO_DUNG }
    }
}

struct TrangThaiChung {
    /// Lần cuối con có động tĩnh (một dòng stdout).
    hoat_dong: Mutex<Instant>,
    /// Lúc gửi lệnh dừng.
    dung_luc: Mutex<Option<Instant>>,
    treo: AtomicBool,
    /// Luồng đọc đã xong; luồng canh dừng theo.
    ket_thuc: AtomicBool,
}

fn khoa<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct ChayTienTrinh {
    con: Arc<Mutex<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    chung: Arc<TrangThaiChung>,
}

impl ChayTienTrinh {
    /// Trả về tiến trình và kênh sự kiện của con; kênh luôn kết thúc bằng `Xong` hoặc `Loi` rồi đóng.
    pub fn bat_dau(may: Arc<dyn MayQuet>, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32, han: HanCho) -> Result<(Self, Receiver<SuKienQuet>), LoiQuet> {
        let lenh = may.lenh_con(tb, ch, thu_muc, so_dau)?;
        Self::chay_lenh(may, lenh.thanh_command(), han)
    }

    fn chay_lenh(may: Arc<dyn MayQuet>, mut lenh: std::process::Command, han: HanCho) -> Result<(Self, Receiver<SuKienQuet>), LoiQuet> {
        lenh.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: không bật cửa sổ console đen cho tiến trình con
            lenh.creation_flags(0x0800_0000);
        }
        let mut con = lenh.spawn().map_err(|e| LoiQuet::Khac(format!("không chạy được tiến trình quét: {e}")))?;
        let (stdin, stdout, stderr) = (con.stdin.take(), con.stdout.take(), con.stderr.take());
        let con = Arc::new(Mutex::new(con));
        let chung = Arc::new(TrangThaiChung { hoat_dong: Mutex::new(Instant::now()), dung_luc: Mutex::new(None), treo: AtomicBool::new(false), ket_thuc: AtomicBool::new(false) });
        let (gui, nhan) = channel();
        let loi_cuoi = Arc::new(Mutex::new(String::new()));

        if let Some(e) = stderr {
            let loi_cuoi = Arc::clone(&loi_cuoi);
            std::thread::spawn(move || doc_stderr(e, &loi_cuoi));
        }
        {
            let (con, chung) = (Arc::clone(&con), Arc::clone(&chung));
            std::thread::spawn(move || canh_con(&con, &chung, han));
        }
        if let Some(o) = stdout {
            let (con, chung) = (Arc::clone(&con), Arc::clone(&chung));
            std::thread::spawn(move || doc_stdout(o, may.as_ref(), &con, &chung, &loi_cuoi, &gui));
        }
        Ok((Self { con, stdin: Mutex::new(stdin), chung }, nhan))
    }

    /// Yêu cầu con ngừng nạp giấy; `HanCho::dung` giây sau mà chưa thoát thì kill.
    pub fn dung(&self) {
        *khoa(&self.chung.dung_luc) = Some(Instant::now());
        if let Some(si) = khoa(&self.stdin).as_mut() {
            // Con đã thoát thì ghi lỗi (ống đóng): không sao
            let _ = writeln!(si, "{LENH_DUNG}").and_then(|_| si.flush());
        }
    }

    /// Con đã thoát (và được dọn) chưa.
    #[cfg(test)]
    pub fn da_thoat(&self) -> bool {
        khoa(&self.con).try_wait().is_ok_and(|t| t.is_some())
    }
}

impl Drop for ChayTienTrinh {
    /// Không để tiến trình mồ côi.
    fn drop(&mut self) {
        self.chung.ket_thuc.store(true, Ordering::SeqCst);
        let mut con = khoa(&self.con);
        if con.try_wait().ok().flatten().is_none() {
            let _ = con.kill();
            let _ = con.wait();
        }
    }
}

fn doc_stderr(mut e: impl Read, loi_cuoi: &Mutex<String>) {
    let mut buf = [0u8; 512];
    while let Ok(n @ 1..) = e.read(&mut buf) {
        let mut s = khoa(loi_cuoi);
        s.push_str(&String::from_utf8_lossy(&buf[..n]));
        if s.len() > STDERR_TOI_DA {
            let cat = s.len() - STDERR_TOI_DA;
            let cat = (cat..s.len()).find(|&i| s.is_char_boundary(i)).unwrap_or(s.len());
            s.drain(..cat);
        }
    }
}

/// Canh: im lặng quá hạn hoặc dừng mà không thoát thì kill.
fn canh_con(con: &Mutex<Child>, chung: &TrangThaiChung, han: HanCho) {
    while !chung.ket_thuc.load(Ordering::SeqCst) {
        std::thread::sleep(NHIP);
        let im_lang = khoa(&chung.hoat_dong).elapsed() > han.im_lang;
        let dung_qua_han = khoa(&chung.dung_luc).is_some_and(|t| t.elapsed() > han.dung);
        if im_lang || dung_qua_han {
            if im_lang && !dung_qua_han {
                chung.treo.store(true, Ordering::SeqCst);
            }
            let _ = khoa(con).kill();
            return;
        }
    }
}

fn doc_stdout(o: impl Read, may: &dyn MayQuet, con: &Mutex<Child>, chung: &TrangThaiChung, loi_cuoi: &Mutex<String>, gui: &Sender<SuKienQuet>) {
    let mut da_ket = false;
    for dong in BufReader::new(o).split(b'\n').map_while(Result::ok) {
        *khoa(&chung.hoat_dong) = Instant::now();
        let Some(sk) = may.doc_dong(&String::from_utf8_lossy(&dong)) else { continue };
        da_ket |= matches!(sk, SuKienQuet::Xong | SuKienQuet::Loi { .. });
        if gui.send(sk).is_err() {
            break;
        }
    }
    // stdout đã đóng: chờ con thoát hẳn để biết mã thoát
    let thoat = loop {
        if let Some(t) = khoa(con).try_wait().ok().flatten() {
            break Some(t);
        }
        if chung.ket_thuc.load(Ordering::SeqCst) {
            break None;
        }
        std::thread::sleep(NHIP);
    };
    chung.ket_thuc.store(true, Ordering::SeqCst);
    if da_ket {
        return;
    }
    let yeu_cau_dung = khoa(&chung.dung_luc).is_some();
    let sk = if chung.treo.load(Ordering::SeqCst) {
        SuKienQuet::Loi { loi: LoiQuet::Treo }
    } else if yeu_cau_dung || thoat.is_some_and(|t| t.success()) {
        SuKienQuet::Xong
    } else {
        let e = khoa(loi_cuoi).trim().to_string();
        let mac_dinh = SuKienQuet::Loi { loi: if e.is_empty() { LoiQuet::MatKetNoi } else { LoiQuet::Khac(e.clone()) } };
        may.ket_thuc_tu_thoat(thoat.and_then(|t| t.code()), &e).unwrap_or(mac_dinh)
    };
    let _ = gui.send(sk);
}

/// Sự kiện cho giao diện, sau khi trang đã xử lý.
pub enum SuKien {
    /// `so` = số thứ tự trong tên file `p%06d.jpg`: giao diện xếp theo `so`, không theo thứ tự xong.
    Trang { so: u32, tep: PathBuf, mat: MatTrang, ket_qua: Result<KetQuaTrang, String> },
    CanhBao(String),
    /// Số trang đang chờ xử lý (đổi mỗi khi thay đổi).
    HangDoi(usize),
    Loi(LoiQuet),
    /// Con đã xong và mọi trang đã xử lý.
    Xong,
}

/// Một lượt quét đầy đủ: con + hàng đợi xử lý trang. Bỏ đi (`Drop`) là kill con.
pub struct PhienQuet {
    pub tien_trinh: ChayTienTrinh,
    pub nhan: Receiver<SuKien>,
}

impl PhienQuet {
    /// `danh_thuc` gọi sau mỗi sự kiện gửi đi (vd `ctx.request_repaint()`).
    #[allow(clippy::too_many_arguments)]
    pub fn bat_dau(may: Arc<dyn MayQuet>, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32, nguong: NguongTrang, han: HanCho, danh_thuc: Arc<dyn Fn() + Send + Sync>) -> Result<Self, LoiQuet> {
        let (tien_trinh, nhan_con) = ChayTienTrinh::bat_dau(may, tb, ch, thu_muc, so_dau, han)?;
        let (gui, nhan) = channel();
        let so_luong = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 4);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(so_luong).build().map_err(|e| LoiQuet::Khac(e.to_string()))?;
        let nhi_phan = (ch.mau == Mau::DenTrang).then_some(ch.jpeg_q);
        std::thread::spawn(move || bom_su_kien(&nhan_con, pool, nguong, nhi_phan, &gui, &danh_thuc));
        Ok(Self { tien_trinh, nhan })
    }
}

/// `nhi_phan`: chất lượng JPEG khi chế độ Đen trắng (mỗi trang được nhị phân hoá trước khi xử lý tiếp).
fn bom_su_kien(nhan: &Receiver<SuKienQuet>, pool: rayon::ThreadPool, nguong: NguongTrang, nhi_phan: Option<u8>, gui: &Sender<SuKien>, danh_thuc: &Arc<dyn Fn() + Send + Sync>) {
    let cho = Arc::new(AtomicUsize::new(0));
    let gui_di = |sk: SuKien| {
        let _ = gui.send(sk);
        danh_thuc();
    };
    for sk in nhan.iter() {
        match sk {
            SuKienQuet::ThietBi { .. } => {}
            SuKienQuet::CanhBao { chu } => gui_di(SuKien::CanhBao(chu)),
            SuKienQuet::Trang { duong_dan, mat, dpi, .. } => {
                let so = duong_dan.file_name().and_then(|n| n.to_str()).and_then(so_tu_ten_tep).unwrap_or(0);
                gui_di(SuKien::HangDoi(cho.fetch_add(1, Ordering::SeqCst) + 1));
                let (cho, gui, danh_thuc) = (Arc::clone(&cho), gui.clone(), Arc::clone(danh_thuc));
                pool.spawn(move || {
                    // Panic khi xử lý 1 trang chỉ thành lỗi của trang đó: không chặn, pool rayon huỷ cả tiến trình app
                    // và hàng đợi `cho` không bao giờ về 0
                    let ket_qua = crate::chung::chan_panic::chay("xử lý trang", || match nhi_phan.map(|q| nhi_phan_hoa_tep(&duong_dan, q, dpi)) {
                        Some(Err(e)) => Err(e),
                        _ => xu_ly_trang(&duong_dan, dpi, nguong),
                    });
                    let _ = gui.send(SuKien::Trang { so, tep: duong_dan, mat, ket_qua });
                    let con_lai = cho.fetch_sub(1, Ordering::SeqCst) - 1;
                    let _ = gui.send(SuKien::HangDoi(con_lai));
                    danh_thuc();
                });
            }
            SuKienQuet::Loi { loi } => {
                cho_het_hang_doi(&cho);
                gui_di(SuKien::Loi(loi));
            }
            SuKienQuet::Xong => {
                cho_het_hang_doi(&cho);
                gui_di(SuKien::Xong);
            }
        }
    }
}

/// Xong / lỗi chỉ báo sau khi mọi trang đã nhận đều xử lý xong, để giao diện không kết thúc sớm.
fn cho_het_hang_doi(cho: &AtomicUsize) {
    while cho.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::gia::{self, MayQuetGia};
    use crate::chuc_nang::scan_canon::core::may_quet::{LenhCon, Mat, Mau};
    use crate::chung::phan_tich::chi_so_trang::LoaiTrang;

    /// Việc của tiến trình con: chạy lại chính file test này với con giả; chỉ làm gì khi có biến môi trường.
    #[test]
    #[ignore]
    fn con_gia() {
        if std::env::var(gia::BIEN_MOI_TRUONG).is_ok() {
            // Bộ chạy test in "test <tên> ... " không xuống dòng: xuống dòng để sự kiện đầu nằm trên dòng riêng
            println!();
            gia::chay_con().expect("con giả chạy được");
        }
    }

    fn lenh_con_gia() -> LenhCon {
        let ten = format!("{}::con_gia", module_path!().split_once("::").map_or("", |(_, r)| r));
        LenhCon {
            chuong_trinh: std::env::current_exe().unwrap(),
            doi_so: ["--exact", &ten, "--ignored", "--nocapture", "--test-threads=1"].map(String::from).to_vec(),
            moi_truong: vec![],
        }
    }

    fn may_gia(so_trang: u32, nap_chong_o: Option<u32>, tre_ms: u64) -> Arc<MayQuetGia> {
        Arc::new(MayQuetGia { so_trang, nap_chong_o, tre_ms, lenh: Some(lenh_con_gia()), loi_kiem_tra: None })
    }

    fn cau_hinh() -> CauHinhQuet {
        CauHinhQuet { dpi: 100, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() }
    }

    fn tb() -> ThietBi {
        ThietBi { ma: "gia:0".into(), ten: "gia".into() }
    }

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_tt_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn bat_dau(may: Arc<MayQuetGia>, d: &Path, han: HanCho) -> (ChayTienTrinh, Receiver<SuKienQuet>) {
        ChayTienTrinh::bat_dau(may, &tb(), &cau_hinh(), d, 1, han).expect("chạy được con")
    }

    const CHO: Duration = Duration::from_secs(60);

    #[test]
    fn nhan_du_trang_theo_thu_tu_roi_xong() {
        let d = thu_muc_tam("du");
        let (_tt, nhan) = bat_dau(may_gia(6, None, 0), &d, HanCho::default());
        let sk: Vec<_> = nhan.iter().collect();
        let ten: Vec<_> = sk.iter().filter_map(|s| if let SuKienQuet::Trang { duong_dan, .. } = s { duong_dan.file_name().map(|n| n.to_string_lossy().into_owned()) } else { None }).collect();
        assert_eq!(ten, (1..=6).map(|i| format!("p{i:06}.jpg")).collect::<Vec<_>>());
        assert_eq!(sk.last(), Some(&SuKienQuet::Xong));
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Xong | SuKienQuet::Loi { .. })).count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nap_chong_bao_loi_va_giu_trang_truoc() {
        let d = thu_muc_tam("chong");
        let (_tt, nhan) = bat_dau(may_gia(10, Some(4), 0), &d, HanCho::default());
        let sk: Vec<_> = nhan.iter().collect();
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count(), 3);
        assert_eq!(sk.last(), Some(&SuKienQuet::Loi { loi: LoiQuet::NapChong }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dung_ngung_quet_giua_chung() {
        let d = thu_muc_tam("dung");
        let (tt, nhan) = bat_dau(may_gia(1000, None, 150), &d, HanCho::default());
        assert!(matches!(nhan.recv_timeout(CHO).unwrap(), SuKienQuet::Trang { .. }));
        tt.dung();
        let sk: Vec<_> = nhan.iter().collect();
        assert_eq!(sk.last(), Some(&SuKienQuet::Xong));
        assert!(sk.len() < 20, "dừng ngay, không quét hết 1000 trang");
        assert!(tt.da_thoat());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn im_lang_qua_han_bao_treo_va_kill_con() {
        let d = thu_muc_tam("treo");
        let han = HanCho { im_lang: Duration::from_secs(1), dung: Duration::from_secs(10) };
        // Sau trang đầu con ngủ 1 giờ: không còn sự kiện nào
        let (tt, nhan) = bat_dau(may_gia(5, None, 3_600_000), &d, han);
        let sk: Vec<_> = nhan.iter().collect();
        assert!(matches!(sk.first(), Some(SuKienQuet::Trang { .. })));
        assert_eq!(sk.last(), Some(&SuKienQuet::Loi { loi: LoiQuet::Treo }));
        assert!(tt.da_thoat(), "con đã bị kill");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dung_ma_con_khong_thoat_thi_kill_sau_han() {
        let d = thu_muc_tam("dungkill");
        let han = HanCho { im_lang: Duration::from_secs(600), dung: Duration::from_millis(500) };
        // Con đang ngủ lâu nên không nghe thấy lệnh dừng
        let (tt, nhan) = bat_dau(may_gia(5, None, 3_600_000), &d, han);
        assert!(matches!(nhan.recv_timeout(CHO).unwrap(), SuKienQuet::Trang { .. }));
        tt.dung();
        let sk: Vec<_> = nhan.iter().collect();
        assert_eq!(sk.last(), Some(&SuKienQuet::Xong), "người dùng đã bấm dừng nên không phải lỗi");
        assert!(tt.da_thoat());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn drop_kill_tien_trinh_con() {
        let d = thu_muc_tam("drop");
        let (tt, nhan) = bat_dau(may_gia(5, None, 3_600_000), &d, HanCho::default());
        assert!(matches!(nhan.recv_timeout(CHO).unwrap(), SuKienQuet::Trang { .. }));
        let con = Arc::clone(&tt.con);
        assert!(khoa(&con).try_wait().unwrap().is_none(), "con còn sống trước khi drop");
        drop(tt);
        assert!(khoa(&con).try_wait().unwrap().is_some(), "con đã bị kill và dọn sau drop");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn con_thoat_loi_khong_co_su_kien_bao_loi_kem_stderr() {
        let mut lenh = std::process::Command::new(std::env::current_exe().unwrap());
        lenh.arg("--khong-co-tuy-chon-nay");
        let (_tt, nhan) = ChayTienTrinh::chay_lenh(may_gia(1, None, 0), lenh, HanCho::default()).unwrap();
        let sk: Vec<_> = nhan.iter().collect();
        assert!(matches!(sk.last(), Some(SuKienQuet::Loi { loi: LoiQuet::Khac(e) }) if !e.is_empty()), "{sk:?}");
    }

    #[test]
    fn khong_chay_duoc_chuong_trinh_la_loi() {
        let may = Arc::new(MayQuetGia { so_trang: 1, nap_chong_o: None, tre_ms: 0, lenh: Some(LenhCon { chuong_trinh: "/khong/co/chuong/trinh".into(), doi_so: vec![], moi_truong: vec![] }), loi_kiem_tra: None });
        assert!(ChayTienTrinh::bat_dau(may, &tb(), &cau_hinh(), Path::new("/x"), 1, HanCho::default()).is_err());
    }

    #[test]
    fn phien_quet_xu_ly_trang_song_song_roi_bao_xong() {
        let d = thu_muc_tam("phien");
        let danh_thuc_dem = Arc::new(AtomicUsize::new(0));
        let dt = Arc::clone(&danh_thuc_dem);
        let phien = PhienQuet::bat_dau(may_gia(5, None, 0), &tb(), &cau_hinh(), &d, 1, NguongTrang::default(), HanCho::default(), Arc::new(move || {
            dt.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
        let sk: Vec<_> = phien.nhan.iter().collect();
        assert!(matches!(sk.last(), Some(SuKien::Xong)), "Xong là sự kiện cuối, sau mọi trang");
        let mut loai: Vec<(u32, LoaiTrang)> = sk
            .iter()
            .filter_map(|s| if let SuKien::Trang { so, ket_qua, .. } = s { Some((*so, ket_qua.as_ref().expect("xử lý được").loai)) } else { None })
            .collect();
        loai.sort_by_key(|(so, _)| *so);
        let mau = gia::kieu_trang;
        let mong_doi: Vec<_> = (1..=5)
            .map(|so| (so, match mau(so) { gia::KieuTrang::Trang => LoaiTrang::Trang, gia::KieuTrang::DauNho => LoaiTrang::NghiTrang, gia::KieuTrang::ChuDam => LoaiTrang::NoiDung }))
            .collect();
        assert_eq!(loai, mong_doi);
        assert!(matches!(sk.iter().rev().find_map(|s| if let SuKien::HangDoi(n) = s { Some(*n) } else { None }), Some(_)));
        assert!(danh_thuc_dem.load(Ordering::SeqCst) >= 6, "đánh thức giao diện sau mỗi sự kiện");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn phien_quet_bao_loi_sau_khi_xu_ly_trang_truoc() {
        let d = thu_muc_tam("phien_loi");
        let phien = PhienQuet::bat_dau(may_gia(8, Some(3), 0), &tb(), &cau_hinh(), &d, 1, NguongTrang::default(), HanCho::default(), Arc::new(|| {})).unwrap();
        let sk: Vec<_> = phien.nhan.iter().collect();
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKien::Trang { ket_qua: Ok(_), .. })).count(), 2);
        assert!(matches!(sk.last(), Some(SuKien::Loi(LoiQuet::NapChong))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
