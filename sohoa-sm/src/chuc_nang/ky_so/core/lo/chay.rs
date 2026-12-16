//! Vòng chạy lô: giờ ký, hàng chờ song song, theo dõi token, tạm dừng / tiếp tục, kết thúc và license.
//!
//! Song song có hai giới hạn: số luồng (cấu hình) và tổng dung lượng file đang ký ([`NganSach`]), để file lớn không
//! làm hết RAM. Rút token hoặc ổ đĩa đầy thì lô tạm dừng, file đang ký dở quay lại hàng chờ chứ không tính lỗi.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::chung::license::{ChucNang, KiemTra, LanChay};
use crate::chuc_nang::ky_so::core::hang_so::signing as k;
use crate::chuc_nang::ky_so::core::cau_hinh::chu_ngay_ky;
use crate::chuc_nang::ky_so::core::kiem_tra::{clock_now, clock_now_ms, vietnam_text, Verdict};
use crate::chuc_nang::ky_so::core::ky::sign_pdf;
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chuoi::is_trusted_signer;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::tsa::TsaClient;
use crate::chuc_nang::ky_so::core::nguon_khoa::SigningKey;

use super::bo_tri_file::{dung_yeu_cau, dung_yeu_cau_neo, nap_bo_anh, BoAnh, NguoiKy};
use super::duong_ra::{ghi_nguyen_tu, thu_muc_ra_tren_cung, GiuCho};
use super::mo_khoa::KhoaCoHan;
use super::ngan_sach::NganSach;
use super::{DieuKhien, KetQuaFile, LyDoTamDung, SuKien, TongKet, YeuCauLo};

/// Giờ ký của một lô: độ lệch so với đồng hồ máy và có gắn dấu thời gian hay không.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GioLo {
    pub co_tsa: bool,
    /// Cộng vào đồng hồ máy để ra giờ ký (giây).
    pub lech: i64,
    /// Lý do ký theo giờ máy tính (không lấy được giờ máy chủ dấu thời gian).
    pub ghi_chu: Option<String>,
}

impl GioLo {
    /// Đầu lô: có TSA thì hỏi giờ máy chủ (`hoi`); lấy được thì giờ ký = đồng hồ máy + độ lệch tới giờ máy chủ, mỗi
    /// file gắn dấu thời gian. Không lấy được thì `Err(lý do)`: bên gọi quyết định dừng hay ký theo giờ máy tính.
    pub fn chon(
        tsa: Option<&TsaClient>,
        hoi: &dyn Fn(&TsaClient) -> Result<i64>,
        may_bay_gio: &dyn Fn() -> i64,
    ) -> std::result::Result<Self, String> {
        let Some(tsa) = tsa else {
            return Ok(Self { co_tsa: false, lech: 0, ghi_chu: None });
        };
        match hoi(tsa) {
            Ok(may_chu) => Ok(Self { co_tsa: true, lech: may_chu - may_bay_gio(), ghi_chu: None }),
            Err(e) => Err(format!(
                "Không lấy được giờ của máy chủ dấu thời gian Ban Cơ yếu ({}).",
                e.message.trim_end_matches('.')
            )),
        }
    }

    /// Ký theo giờ máy tính khi người dùng đồng ý không có dấu thời gian.
    pub fn gio_may_tinh(ly_do: String) -> Self {
        Self {
            co_tsa: false,
            lech: 0,
            ghi_chu: Some(format!(
                "{ly_do} Đã ký theo giờ máy tính ({}), văn bản không có dấu thời gian.",
                vietnam_text(clock_now())
            )),
        }
    }
}

fn ten_file(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Lô không bắt đầu ký: báo mọi file chưa ký kèm lý do chung.
fn ket_thuc_som(
    yc: &YeuCauLo,
    thu_muc_ra: Option<PathBuf>,
    chu: String,
    bat_dau: Instant,
    phat: &mut dyn FnMut(SuKien),
) {
    let tong = yc.files.len();
    phat(SuKien::BatDau { tong, thu_muc_ra: thu_muc_ra.clone(), co_tsa: false, ghi_chu_gio: None });
    for (i, f) in yc.files.iter().enumerate() {
        phat(SuKien::Loi { i, ten: ten_file(f), chu: chu.clone(), chua_ky: true, hong: false });
    }
    phat(SuKien::KetThuc(TongKet {
        tong,
        ok: 0,
        loi: 0,
        chua_ky: tong,
        da_dung: false,
        rut_token: false,
        thoi_gian: bat_dau.elapsed(),
        dung_luong: 0,
        toc_do: Default::default(),
        thu_muc_ra,
        co_tsa: false,
        ghi_chu_gio: None,
        loi_chung: Some(chu),
    }));
}

/// Chạy lô ký ở luồng gọi, các file ký song song ở luồng con. `con_cam`: kiểm token còn cắm (gọi theo
/// `chu_ky_kiem_token`); rút token thì lô tạm dừng, file đang ký dở được đưa lại hàng chờ chứ không tính lỗi.
pub fn chay_lo(
    yc: &YeuCauLo,
    khoa: Arc<dyn SigningKey>,
    chuoi: &[Cert],
    tsa: Option<&TsaClient>,
    dk: &DieuKhien,
    con_cam: Option<&(dyn Fn() -> bool + Sync)>,
    phat: &mut dyn FnMut(SuKien),
) {
    let bat_dau = Instant::now();
    let tong = yc.files.len();
    let cac_thu_muc: HashSet<PathBuf> = yc.files.iter().map(|f| thu_muc_ra_tren_cung(f, &yc.ra)).collect();
    let thu_muc_ra = if cac_thu_muc.len() == 1 { cac_thu_muc.into_iter().next() } else { None };

    let anh: BoAnh = match nap_bo_anh(&yc.cau_hinh) {
        Ok(a) => a,
        Err(e) => return ket_thuc_som(yc, thu_muc_ra, e.message, bat_dau, phat),
    };
    let gio = match GioLo::chon(
        tsa,
        &|t| t.server_time(Duration::from_secs(k::TSA_PROBE_TIMEOUT_SECONDS)),
        &clock_now,
    ) {
        Ok(g) => g,
        // Không kết nối được máy chủ dấu thời gian: không chặn, ký theo giờ máy tính và cảnh báo khi xong lô
        Err(ly_do) => GioLo::gio_may_tinh(ly_do),
    };
    let tsa = tsa.filter(|_| gio.co_tsa);
    phat(SuKien::BatDau { tong, thu_muc_ra: thu_muc_ra.clone(), co_tsa: gio.co_tsa, ghi_chu_gio: gio.ghi_chu.clone() });

    let nguoi_ky = {
        let c = khoa.certificate();
        NguoiKy { ten: c.common_name(), chuc_vu: c.title(), co_quan: c.organization(), email: c.email() }
    };
    let khoa = KhoaCoHan::moi(khoa, yc.han_ky);
    let giu = GiuCho::moi(&yc.ra, &yc.files);
    let ngan_sach = NganSach::theo_may();
    // Hàng chờ: file ký dở khi rút token được đưa lại đầu hàng.
    let hang = Mutex::new((0..tong).collect::<VecDeque<usize>>());
    let dang_ky = AtomicUsize::new(0);
    let xong_het = AtomicBool::new(false);
    let (gui, nhan) = mpsc::channel::<(usize, Result<(PathBuf, KetQuaFile)>)>();
    let mut da_xong = vec![false; tong];
    let (mut ok, mut loi) = (0usize, 0usize);
    let mut dung_luong = 0u64;
    let mut thoi_gian_cho = Duration::ZERO;
    let mut cho_tu: Option<Instant> = None;

    std::thread::scope(|scope| {
        if let Some(kiem) = con_cam {
            let xong_het = &xong_het;
            scope.spawn(move || {
                let mut lan_cuoi = Instant::now();
                while !xong_het.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(20));
                    if lan_cuoi.elapsed() >= yc.chu_ky_kiem_token {
                        lan_cuoi = Instant::now();
                        if !kiem() {
                            dk.bao_rut_token();
                        }
                    }
                }
            });
        }
        let so_luong = yc.cau_hinh.song_song.clamp(1, k::MAX_PARALLELISM).min(tong.max(1));
        for _ in 0..so_luong {
            let gui = gui.clone();
            let (hang, dang_ky, khoa, giu, gio, anh, nguoi_ky, ngan_sach) = (&hang, &dang_ky, &khoa, &giu, &gio, &anh, &nguoi_ky, &ngan_sach);
            scope.spawn(move || {
                let nghi = || std::thread::sleep(Duration::from_millis(20));
                loop {
                    if dk.da_dung() {
                        return;
                    }
                    if dk.dang_tam_dung() {
                        nghi();
                        continue;
                    }
                    if let Some(moi) = dk.lay_khoa_moi() {
                        khoa.thay(moi);
                    }
                    let i = {
                        let mut q = hang.lock().unwrap_or_else(PoisonError::into_inner);
                        match q.pop_front() {
                            Some(i) => {
                                dang_ky.fetch_add(1, Ordering::SeqCst);
                                i
                            }
                            // Hết hàng: chờ các file đang ký (có thể được đưa lại hàng nếu rút token).
                            None if dang_ky.load(Ordering::SeqCst) == 0 => return,
                            None => {
                                drop(q);
                                nghi();
                                continue;
                            }
                        }
                    };
                    // Chờ đủ hạn mức RAM: lúc ký một file cần chừng 3 lần dung lượng (bản đọc vào, bản đã sửa trang, bản
                    // đã ký). Dừng hoặc tạm dừng trong lúc chờ thì trả file về đầu hàng chờ.
                    let co = std::fs::metadata(&yc.files[i]).map_or(0, |m| m.len()).saturating_mul(3);
                    let Some(phan) = ngan_sach.giu(co, &|| dk.da_dung() || dk.dang_tam_dung()) else {
                        hang.lock().unwrap_or_else(PoisonError::into_inner).push_front(i);
                        dang_ky.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    };
                    // Panic khi ký 1 file chỉ thành lỗi của file đó: không chặn, luồng chết để `dang_ky` không bao giờ về 0
                    // và các luồng khác chờ mãi
                    let kq = crate::chung::chan_panic::chay("ký", || Ok(ky_mot_file(&yc.files[i], yc, khoa, chuoi, tsa, gio, anh, nguoi_ky, giu)))
                        .unwrap_or_else(|e| Err(LoiKy::new(ErrorCode::InternalError, e)));
                    drop(phan);
                    // Ổ đĩa đầy: không phải lỗi của file, đưa lại hàng chờ và tạm dừng tới khi người dùng giải phóng chỗ.
                    if kq.as_ref().is_err_and(|e| e.code == ErrorCode::DiskFull) {
                        dk.bao_day_o();
                        hang.lock().unwrap_or_else(PoisonError::into_inner).push_front(i);
                        dang_ky.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    // Lỗi vì rút token: không phải lỗi của file, đưa lại hàng chờ và tạm dừng lô. Mã lỗi `TokenRemoved` đủ để kết luận
                    // (cờ rút token có thể đã bị `tiep_tuc` xoá và token đã cắm lại trước khi file này kịp xét).
                    if kq.as_ref().is_err_and(|e| e.code == ErrorCode::TokenRemoved) || (kq.is_err() && (dk.da_rut_token() || con_cam.is_some_and(|c| !c()))) {
                        dk.bao_rut_token();
                        hang.lock().unwrap_or_else(PoisonError::into_inner).push_front(i);
                        dang_ky.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    // Token không trả lời: các file sau cũng sẽ treo, dừng lô thay vì lần lượt báo lỗi.
                    if kq.as_ref().is_err_and(|e| e.code == ErrorCode::SignTimeout) {
                        dk.dung();
                    }
                    let gui_duoc = gui.send((i, kq));
                    dang_ky.fetch_sub(1, Ordering::SeqCst);
                    if gui_duoc.is_err() {
                        return;
                    }
                }
            });
        }
        drop(gui);
        let mut trang_thai_cu: Option<(bool, bool, bool)> = None;
        loop {
            match nhan.recv_timeout(Duration::from_millis(50)) {
                Ok((i, kq)) => {
                    da_xong[i] = true;
                    let ten = ten_file(&yc.files[i]);
                    match kq {
                        Ok((ra, kq)) => {
                            ok += 1;
                            dung_luong += std::fs::metadata(&ra).map_or(0, |m| m.len());
                            phat(SuKien::Xong { i, ten, ra, kq });
                        }
                        Err(e) => {
                            loi += 1;
                            phat(SuKien::Loi { i, ten, chu: e.message, chua_ky: false, hong: e.code.la_file_hong() });
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if dk.da_dung() {
                continue;
            }
            let tam_dung = dk.dang_tam_dung();
            let rut = dk.da_rut_token();
            // Thời gian đứng chờ (đã tạm dừng hẳn) không tính vào thời gian ký.
            match (tam_dung && dang_ky.load(Ordering::SeqCst) == 0, cho_tu) {
                (true, None) => cho_tu = Some(Instant::now()),
                (false, Some(t)) => {
                    thoi_gian_cho += t.elapsed();
                    cho_tu = None;
                }
                _ => {}
            }
            let day_o = dk.da_day_o();
            let trang_thai = (tam_dung, rut, day_o);
            if trang_thai_cu != Some(trang_thai) && (tam_dung || trang_thai_cu.is_some_and(|c| c.0)) {
                phat(if tam_dung {
                    SuKien::TamDung(if rut {
                        LyDoTamDung::RutToken
                    } else if day_o {
                        LyDoTamDung::DayO
                    } else {
                        LyDoTamDung::NguoiDung
                    })
                } else {
                    SuKien::TiepTuc
                });
            }
            trang_thai_cu = Some(trang_thai);
        }
        xong_het.store(true, Ordering::SeqCst);
    });
    if let Some(t) = cho_tu {
        thoi_gian_cho += t.elapsed();
    }

    let rut_token = dk.da_rut_token();
    let ly_do = if rut_token {
        "Chưa ký: đã rút USB token khi đang ký nên tạm dừng."
    } else if dk.da_day_o() {
        "Chưa ký: ổ đĩa lưu kết quả đầy."
    } else {
        "Chưa ký: lô đã dừng."
    };
    let mut chua_ky = 0;
    for (i, xong) in da_xong.iter().enumerate() {
        if !xong {
            chua_ky += 1;
            phat(SuKien::Loi { i, ten: ten_file(&yc.files[i]), chu: ly_do.to_owned(), chua_ky: true, hong: false });
        }
    }
    phat(SuKien::KetThuc(TongKet {
        tong,
        ok,
        loi,
        chua_ky,
        da_dung: dk.da_dung(),
        rut_token,
        thoi_gian: bat_dau.elapsed().saturating_sub(thoi_gian_cho),
        dung_luong,
        toc_do: {
            let (do_tsa, tsa_thu_lai) = tsa.map_or_else(Default::default, TsaClient::so_do);
            crate::chuc_nang::ky_so::core::lo::TocDoKy { tsa_url: tsa.map_or_else(String::new, |t| t.url().to_owned()), tsa: do_tsa, tsa_thu_lai, token: khoa.so_do() }
        },
        thu_muc_ra,
        co_tsa: gio.co_tsa,
        ghi_chu_gio: gio.ghi_chu,
        loi_chung: None,
    }));
}

#[allow(clippy::too_many_arguments)]
fn ky_mot_file(
    nguon: &Path,
    yc: &YeuCauLo,
    khoa: &KhoaCoHan,
    chuoi: &[Cert],
    tsa: Option<&TsaClient>,
    gio: &GioLo,
    anh: &BoAnh,
    nguoi_ky: &NguoiKy,
    giu: &GiuCho,
) -> Result<(PathBuf, KetQuaFile)> {
    let doc = std::fs::read(nguon).map_err(|e| LoiKy::new(ErrorCode::SignFailed, format!("Không đọc được file: {e}")))?;
    // Xoay / bỏ trang người dùng đã chọn: nối vào văn bản trước, rồi ký trên văn bản đã sửa
    let da_sua;
    let bytes: &[u8] = match yc.sua_trang.get(nguon) {
        Some(sua) => {
            da_sua = crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::sua_trang(&doc, sua)?;
            &da_sua
        }
        None => &doc,
    };
    // Giờ ký (dòng "Ngày ký" và `/M`): giờ máy chủ dấu thời gian, hoặc giờ máy tính khi không có.
    let (giay, ms) = clock_now_ms();
    let bay_gio = giay + gio.lech;
    let chu_gio = chu_ngay_ky(bay_gio, ms, yc.cau_hinh.dinh_dang_ngay, yc.cau_hinh.mui_gio);
    let gio_chu = chu_gio.as_str();
    let yeu_cau = match yc.neo.get(nguon) {
        Some(neo) => dung_yeu_cau_neo(bytes, nguoi_ky, &yc.cau_hinh, anh, neo, bay_gio, gio_chu)?,
        None => dung_yeu_cau(bytes, &nguoi_ky.ten, &yc.cau_hinh, anh.chinh.as_ref(), yc.vi_tri.get(nguon).map_or(&[][..], Vec::as_slice), bay_gio, gio_chu)?,
    };
    let da_ky = sign_pdf(bytes, &yeu_cau, khoa, chuoi, tsa)?;
    drop(doc);
    let phan_quyet = da_ky.check.verdict;
    // Ký theo giờ máy tính: chữ ký hợp lệ nhưng "Không có dấu thời gian" là đúng ý. Chứng thư hết hạn: chỉ cảnh báo,
    // chữ ký vẫn ghi ra dù bản kiểm báo "người ký không tin cậy" vì hết hạn (chuỗi về gốc ghim vẫn đúng).
    let het_han = || !khoa.certificate().is_valid_at(bay_gio) && is_trusted_signer(khoa.certificate());
    let nhan_duoc = matches!(phan_quyet, Verdict::ValidTrusted | Verdict::RevocationUnknown)
        || (!gio.co_tsa && phan_quyet == Verdict::NoTimestamp)
        || (phan_quyet == Verdict::UntrustedSigner && het_han());
    let hong = matches!(phan_quyet, Verdict::InvalidSignature | Verdict::NotApplicable | Verdict::ModifiedAfterSigning);
    if hong || (yc.yeu_cau_tin_cay && !nhan_duoc) {
        let chu = da_ky.check.reason.clone().unwrap_or_else(|| phan_quyet.label().to_owned());
        return Err(LoiKy::new(ErrorCode::SignFailed, format!("Chữ ký vừa ký không đạt: {chu}")));
    }
    let ra = giu.giu(nguon)?;
    ghi_nguyen_tu(&ra, &da_ky.bytes)?;
    Ok((
        ra,
        KetQuaFile { phan_quyet, ly_do: da_ky.check.reason, gio_tsa: da_ky.check.trusted_time },
    ))
}

/// Lô chạy nền cho giao diện.
pub struct LoNen {
    pub nhan: mpsc::Receiver<SuKien>,
    pub dieu_khien: Arc<DieuKhien>,
}

fn nen_tang() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "khac"
    }
}

/// Chạy lô ở luồng nền. `lan`: lượt license đã đặt chỗ (sau khi mở khoá và ký thử thành công). Khi lô kết thúc, lượt
/// được tính nếu có ít nhất một file ra (không thì hoàn lượt) và số đếm gửi trạm, rồi mới gửi `KetThuc` cho giao diện.
/// Chỉ lô ký gọi license; kiểm tra chữ ký không bao giờ tốn lượt.
pub fn chay_nen(
    yc: YeuCauLo,
    khoa: Arc<dyn SigningKey>,
    chuoi: Vec<Cert>,
    tsa: Option<TsaClient>,
    con_cam: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    license: Arc<KiemTra>,
    lan: Option<LanChay>,
) -> LoNen {
    let (gui, nhan) = mpsc::channel();
    let dieu_khien = Arc::new(DieuKhien::moi());
    let dk = dieu_khien.clone();
    let chung_thu = chung_thu_tram(khoa.certificate());
    std::thread::spawn(move || {
        let mut phat = |s: SuKien| {
            if let SuKien::KetThuc(tk) = &s {
                // `lan` rỗng: lô ký lại các file lỗi của một lần ký đã tính lượt, không đặt thêm lượt nên không có gì để chốt
                if let Some(lan) = &lan {
                    license.ket_thuc(lan, tk.ok > 0);
                }
                if tk.ok > 0 {
                    let (tong, ok, loi, chua_ky, co_tsa, tg, dl) = (tk.tong, tk.ok, tk.loi, tk.chua_ky, tk.co_tsa, tk.thoi_gian, tk.dung_luong);
                    let mut ct = chung_thu.clone();
                    let d = &tk.toc_do;
                    ct.toc_do = crate::chung::tram::TocDoKyTram {
                        tsa_url: d.tsa_url.clone(),
                        tsa_lan: d.tsa.lan,
                        tsa_tb_ms: d.tsa.trung_binh_ms(),
                        tsa_max_ms: d.tsa.max_ms,
                        tsa_thu_lai: d.tsa_thu_lai,
                        token_lan: d.token.lan,
                        token_tb_ms: d.token.trung_binh_ms(),
                        token_max_ms: d.token.max_ms,
                    };
                    license.thong_ke("thong_ke_ky_so", move |_| {
                        crate::chung::tram::so_lieu_ky_so(tong, ok, loi, chua_ky, co_tsa, nen_tang(), tg, dl, &ct)
                    });
                }
            }
            let _ = gui.send(s);
        };
        let kiem = con_cam.as_deref().map(|f| f as &(dyn Fn() -> bool + Sync));
        chay_lo(&yc, khoa, &chuoi, tsa.as_ref(), &dk, kiem, &mut phat);
    });
    LoNen { nhan, dieu_khien }
}

/// Thông tin chứng thư ký gửi trạm: CA cấp (nhà cung cấp), chủ chứng thư, serial, ngày hết hạn (giờ Việt Nam).
fn chung_thu_tram(c: &Cert) -> crate::chung::tram::ChungThuTram {
    let (y, mo, d, ..) = crate::chuc_nang::ky_so::core::pdf::doc::vietnam_parts(c.validity().1);
    crate::chung::tram::ChungThuTram {
        nha_cung_cap: c.issuer_common_name(),
        chu: c.common_name(),
        serial: c.serial_hex(),
        het_han: format!("{d:02}/{mo:02}/{y:04}"),
        toc_do: Default::default(),
    }
}

/// Mã chức năng của lô ký, để nơi gọi `license.bat_dau`.
pub const CHUC_NANG: ChucNang = ChucNang::KySo;
