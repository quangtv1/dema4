//! Máy quét giả: sinh ảnh JPEG theo mẫu cố định và in sự kiện đúng giao thức, dùng cho test và chạy thử không có máy.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::giao_thuc;
use super::may_quet::{ten_tep_trang, CauHinhQuet, LenhCon, LoiQuet, Mat, MatTrang, MayQuet, Mau, SuKienQuet, ThietBi};

/// Biến môi trường chứa `ThamSoGia` (JSON) cho tiến trình con giả.
pub const BIEN_MOI_TRUONG: &str = "SC_CON_GIA";

/// Nội dung một trang giả.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KieuTrang {
    /// Trắng tinh.
    Trang,
    /// Nhiều dòng chữ đậm.
    ChuDam,
    /// Chỉ một khối nhỏ (số trang, dấu mờ): chỉ số trắng nằm giữa hai ngưỡng mặc định.
    DauNho,
}

/// Mẫu cố định theo số thứ tự trang (1-based): nội dung, trắng, nội dung, dấu nhỏ.
pub fn kieu_trang(so: u32) -> KieuTrang {
    match so % 4 {
        1 => KieuTrang::ChuDam,
        2 => KieuTrang::Trang,
        3 => KieuTrang::ChuDam,
        _ => KieuTrang::DauNho,
    }
}

/// Tham số con giả; app mẹ đặt qua `BIEN_MOI_TRUONG`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThamSoGia {
    pub so_trang: u32,
    /// Số thứ tự trang bị nạp chồng: tới trang này con báo lỗi rồi thoát, không ghi trang đó.
    pub nap_chong_o: Option<u32>,
    pub thu_muc: PathBuf,
    pub so_dau: u32,
    pub dpi: u32,
    pub mau: Mau,
    pub mat: Mat,
    pub jpeg_q: u8,
    /// Nghỉ giữa hai trang (mili giây).
    pub tre_ms: u64,
}

/// Cạnh ảnh A4 ở `dpi`.
pub fn kich_thuoc_a4(dpi: u32) -> (u32, u32) {
    ((8.27 * dpi as f32).round() as u32, (11.69 * dpi as f32).round() as u32)
}

/// Sinh một ảnh JPEG A4 ở `dpi` theo `kieu`.
pub fn sinh_jpeg(kieu: KieuTrang, dpi: u32, mau: Mau, chat_luong: u8) -> Result<Vec<u8>, String> {
    let (rong, cao) = kich_thuoc_a4(dpi);
    let (r, c) = (rong as usize, cao as usize);
    let mut xam = vec![250u8; r * c];
    let don_vi = dpi as usize / 100;
    // Vùng "chữ" là các vạch ngang mảnh (1/3 diện tích): nền cục bộ vẫn sáng nên dò trắng thấy nét mực,
    // khác khối đặc (khối đặc làm nền cục bộ tối theo)
    let mut to = |x0: usize, y0: usize, w: usize, h: usize| {
        for y in y0..(y0 + h).min(c) {
            if (y - y0) % (6 * don_vi) < 2 * don_vi {
                xam[y * r + x0..(x0 + w).min(r) + y * r].fill(30);
            }
        }
    };
    match kieu {
        KieuTrang::Trang => {}
        KieuTrang::ChuDam => {
            // Các dòng chữ cao 12 đơn vị, cách 24, hai bên lề 120
            let mut y = 150 * don_vi;
            while y + 12 * don_vi < c - 150 * don_vi {
                to(120 * don_vi, y, r - 240 * don_vi, 12 * don_vi);
                y += 24 * don_vi;
            }
        }
        // Một khối nhỏ gần chân trang (số trang, dấu mờ): chiếm ~2 % diện tích dò
        KieuTrang::DauNho => to(r / 2 - 90 * don_vi, c * 85 / 100 - 40 * don_vi, 180 * don_vi, 80 * don_vi),
    }
    let mut ra = Vec::new();
    let bm = jpeg_encoder::Encoder::new(&mut ra, chat_luong.clamp(1, 100));
    match mau {
        Mau::Xam | Mau::DenTrang => bm.encode(&xam, rong as u16, cao as u16, jpeg_encoder::ColorType::Luma),
        Mau::Mau => {
            let rgb: Vec<u8> = xam.iter().flat_map(|&v| [v, v, v]).collect();
            bm.encode(&rgb, rong as u16, cao as u16, jpeg_encoder::ColorType::Rgb)
        }
    }
    .map_err(|e| e.to_string())?;
    Ok(ra)
}

/// Việc của tiến trình con giả: ghi từng trang và in sự kiện; dừng khi `dung` bật.
pub fn chay(ts: &ThamSoGia, ra: &mut dyn Write, dung: &AtomicBool) -> std::io::Result<()> {
    std::fs::create_dir_all(&ts.thu_muc)?;
    let mut gui = |sk: &SuKienQuet| -> std::io::Result<()> {
        writeln!(ra, "{}", giao_thuc::ma_hoa(sk))?;
        ra.flush()
    };
    for i in 0..ts.so_trang {
        if dung.load(Ordering::SeqCst) {
            break;
        }
        let so = ts.so_dau + i;
        if ts.nap_chong_o == Some(so) {
            return gui(&SuKienQuet::Loi { loi: LoiQuet::NapChong });
        }
        let jpeg = match sinh_jpeg(kieu_trang(so), ts.dpi, ts.mau, ts.jpeg_q) {
            Ok(j) => j,
            Err(e) => return gui(&SuKienQuet::Loi { loi: LoiQuet::Khac(e) }),
        };
        let tep = ts.thu_muc.join(ten_tep_trang(so));
        // Ghi qua file tạm rồi đổi tên: app không bao giờ thấy file ghi dở
        let tam = tep.with_extension("jpg.tmp");
        std::fs::write(&tam, &jpeg)?;
        std::fs::rename(&tam, &tep)?;
        let mat = if ts.mat == Mat::HaiMat && i % 2 == 1 { MatTrang::Sau } else { MatTrang::Truoc };
        let (rong, cao) = kich_thuoc_a4(ts.dpi);
        gui(&SuKienQuet::Trang { duong_dan: tep, mat, dpi: ts.dpi, rong, cao })?;
        if ts.tre_ms > 0 {
            std::thread::sleep(Duration::from_millis(ts.tre_ms));
        }
    }
    gui(&SuKienQuet::Xong)
}

/// Điểm vào của tiến trình con giả: đọc tham số từ môi trường, nghe `dung` trên stdin, in sự kiện ra stdout.
pub fn chay_con() -> Result<(), String> {
    let json = std::env::var(BIEN_MOI_TRUONG).map_err(|e| e.to_string())?;
    let ts: ThamSoGia = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let dung = Arc::new(AtomicBool::new(false));
    let dung_con = Arc::clone(&dung);
    std::thread::spawn(move || {
        for dong in std::io::stdin().lock().lines().map_while(Result::ok) {
            if giao_thuc::la_lenh_dung(&dong) {
                dung_con.store(true, Ordering::SeqCst);
                break;
            }
        }
    });
    chay(&ts, &mut std::io::stdout(), &dung).map_err(|e| e.to_string())
}

/// Đối số chọn con giả khi chạy chính binary của app (thử không có máy).
pub const CO_QUET_GIA: &str = "--quet-gia";

/// Chế độ chạy thử không cần máy: `dema4_saomai --quet-gia [số trang] [trang nạp chồng]` mở app với máy quét giả.
/// Tiến trình con giả cũng là `--quet-gia` nhưng có biến môi trường `BIEN_MOI_TRUONG`.
static DEMO: std::sync::OnceLock<(u32, Option<u32>)> = std::sync::OnceLock::new();

/// Bật chế độ thử từ các đối số sau `--quet-gia`.
pub fn bat_demo(doi_so: &[String]) {
    let so_trang = doi_so.first().and_then(|s| s.parse().ok()).filter(|n| (1..=5000).contains(n)).unwrap_or(40);
    let nap_chong_o = doi_so.get(1).and_then(|s| s.parse().ok());
    let _ = DEMO.set((so_trang, nap_chong_o));
}

/// Máy giả của chế độ thử; `None` khi không chạy với `--quet-gia`.
pub fn may_demo() -> Option<MayQuetGia> {
    let (so_trang, nap_chong_o) = *DEMO.get()?;
    let chuong_trinh = std::env::current_exe().ok()?;
    Some(MayQuetGia { nap_chong_o, tre_ms: 150, lenh: Some(LenhCon { chuong_trinh, doi_so: vec![CO_QUET_GIA.into()], moi_truong: vec![] }), ..MayQuetGia::moi(so_trang) })
}

/// Tiến trình con giả (có biến môi trường tham số) hay chế độ thử của app (không có).
pub fn la_tien_trinh_con() -> bool {
    std::env::var_os(BIEN_MOI_TRUONG).is_some()
}

/// Điểm vào từ `main` cho con giả; trả mã thoát.
pub fn chay_dong_lenh() -> i32 {
    match chay_con() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// Backend giả. `lenh` là lệnh chạy tiến trình con (gọi lại `chay_con`); không có thì chỉ liệt kê máy được.
pub struct MayQuetGia {
    pub so_trang: u32,
    pub nap_chong_o: Option<u32>,
    pub tre_ms: u64,
    pub lenh: Option<LenhCon>,
    /// Lỗi trả về khi kiểm tra kết nối (để thử đường lỗi); `None` → kết nối tốt.
    pub loi_kiem_tra: Option<LoiQuet>,
}

impl MayQuetGia {
    pub fn moi(so_trang: u32) -> Self {
        Self { so_trang, nap_chong_o: None, tre_ms: 0, lenh: None, loi_kiem_tra: None }
    }
}

impl MayQuet for MayQuetGia {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        Ok(vec![ThietBi { ma: "gia:0".into(), ten: "Máy quét giả".into() }])
    }

    fn kiem_tra_ket_noi(&self, _tb: &ThietBi) -> Result<(), LoiQuet> {
        self.loi_kiem_tra.clone().map_or(Ok(()), Err)
    }

    fn lenh_con(&self, _tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        let mut lenh = self.lenh.clone().ok_or_else(|| LoiQuet::Khac("máy quét giả chưa có lệnh chạy".into()))?;
        let ts = ThamSoGia {
            so_trang: self.so_trang,
            nap_chong_o: self.nap_chong_o,
            thu_muc: thu_muc.to_path_buf(),
            so_dau,
            dpi: ch.dpi,
            mau: ch.mau,
            mat: ch.mat,
            jpeg_q: ch.jpeg_q,
            tre_ms: self.tre_ms,
        };
        let json = serde_json::to_string(&ts).map_err(|e| LoiQuet::Khac(e.to_string()))?;
        lenh.moi_truong.push((BIEN_MOI_TRUONG.into(), json));
        Ok(lenh)
    }

    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        giao_thuc::giai_ma(dong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tham_so(thu_muc: &Path, so_trang: u32) -> ThamSoGia {
        ThamSoGia { so_trang, nap_chong_o: None, thu_muc: thu_muc.to_path_buf(), so_dau: 1, dpi: 100, mau: Mau::Mau, mat: Mat::HaiMat, jpeg_q: 80, tre_ms: 0 }
    }

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_gia_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn chay_ra_sk(ts: &ThamSoGia) -> Vec<SuKienQuet> {
        let mut ra = Vec::new();
        chay(ts, &mut ra, &AtomicBool::new(false)).unwrap();
        String::from_utf8(ra).unwrap().lines().filter_map(giao_thuc::giai_ma).collect()
    }

    #[test]
    fn sinh_dung_so_trang_va_trang_trang() {
        let d = thu_muc_tam("sinh");
        let sk = chay_ra_sk(&tham_so(&d, 8));
        let trang: Vec<_> = sk.iter().filter_map(|s| if let SuKienQuet::Trang { duong_dan, mat, .. } = s { Some((duong_dan.clone(), *mat)) } else { None }).collect();
        assert_eq!(trang.len(), 8);
        assert_eq!(sk.last(), Some(&SuKienQuet::Xong));
        // Hai mặt: lẻ = trước, chẵn = sau
        assert_eq!(trang[0].1, MatTrang::Truoc);
        assert_eq!(trang[1].1, MatTrang::Sau);
        let kich_thuoc = |i: usize| std::fs::metadata(&trang[i].0).unwrap().len();
        for (p, _) in &trang {
            assert!(std::fs::read(p).unwrap().starts_with(&[0xff, 0xd8]), "{p:?} phải là JPEG");
        }
        // so 1 = chữ, 2 = trắng, 4 = dấu nhỏ
        assert!(kich_thuoc(1) < kich_thuoc(3), "trắng nhẹ hơn dấu nhỏ");
        assert!(kich_thuoc(3) < kich_thuoc(0), "dấu nhỏ nhẹ hơn trang chữ");
        assert_eq!(trang[0].0.file_name().unwrap(), "p000001.jpg");
        assert!(std::fs::read_dir(&d).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nap_chong_dung_quet_khong_ghi_trang_do() {
        let d = thu_muc_tam("chong");
        let mut ts = tham_so(&d, 10);
        ts.nap_chong_o = Some(4);
        let sk = chay_ra_sk(&ts);
        assert_eq!(sk.iter().filter(|s| matches!(s, SuKienQuet::Trang { .. })).count(), 3);
        assert_eq!(sk.last(), Some(&SuKienQuet::Loi { loi: LoiQuet::NapChong }));
        assert!(!d.join("p000004.jpg").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn so_dau_noi_tiep_va_mot_mat() {
        let d = thu_muc_tam("sodau");
        let mut ts = tham_so(&d, 2);
        ts.so_dau = 7;
        ts.mat = Mat::MotMat;
        let sk = chay_ra_sk(&ts);
        assert!(d.join("p000007.jpg").exists() && d.join("p000008.jpg").exists());
        assert!(sk.iter().all(|s| !matches!(s, SuKienQuet::Trang { mat: MatTrang::Sau, .. })));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dung_truoc_khi_quet_chi_bao_xong() {
        let d = thu_muc_tam("dung");
        let mut ra = Vec::new();
        chay(&tham_so(&d, 5), &mut ra, &AtomicBool::new(true)).unwrap();
        let sk: Vec<_> = String::from_utf8(ra).unwrap().lines().filter_map(giao_thuc::giai_ma).collect();
        assert_eq!(sk, vec![SuKienQuet::Xong]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lenh_con_mang_tham_so_va_thieu_lenh_thi_loi() {
        let ch = CauHinhQuet { dpi: 200, mau: Mau::Xam, mat: Mat::MotMat, jpeg_q: 70, nghieng: true, tu_kho: true, trung_nap: true, kho_giay: Default::default() };
        let tb = ThietBi { ma: "gia:0".into(), ten: "x".into() };
        let mut may = MayQuetGia::moi(3);
        assert!(may.lenh_con(&tb, &ch, Path::new("/x"), 1).is_err());
        may.lenh = Some(LenhCon { chuong_trinh: "dema4".into(), doi_so: vec!["--gia".into()], moi_truong: vec![] });
        let lenh = may.lenh_con(&tb, &ch, Path::new("/x"), 5).unwrap();
        let (k, v) = &lenh.moi_truong[0];
        assert_eq!(k, BIEN_MOI_TRUONG);
        let ts: ThamSoGia = serde_json::from_str(v).unwrap();
        assert_eq!((ts.so_trang, ts.so_dau, ts.dpi, ts.mau, ts.mat), (3, 5, 200, Mau::Xam, Mat::MotMat));
        assert_eq!(may.liet_ke().unwrap().len(), 1);
    }

    /// Máy giả chỉ có khi app chạy với `--quet-gia` (đối số do `main` chuyển vào `bat_demo`); bản thường không có đường nào khác.
    #[test]
    fn may_gia_chi_hien_khi_bat_quet_gia() {
        assert!(may_demo().is_none(), "chưa bật --quet-gia thì không có máy giả");
        assert_ne!(crate::chuc_nang::scan_canon::gui::chon_may().1, "máy giả");
    }
}
