//! Chạy 1 hàng file trên NHIỀU mô hình đọc theo trọng số.
//!
//! - Chia cứng theo vòng: mỗi vòng mô hình i nhận đúng `trong_so_i` file kế tiếp (12 file, 1:2:3 → 2 / 4 / 6).
//! - Mỗi mô hình có hàng file riêng + đúng số luồng song song của nó: mô hình nhanh không phải chờ mô hình chậm.
//! - Lỗi phía mô hình: sai khoá / 404 → loại ngay; mạng / quá tải / máy chủ lỗi → loại sau `LOI_LIEN_TIEP_LOAI` file lỗi
//!   liên tiếp. Mô hình bị loại: file còn trong hàng của nó chia lại theo vòng cho các mô hình còn lại.
//! - Mỗi file tối đa `SO_LAN_TOI_DA` lần đọc (lần 2 ở mô hình khác nếu còn); quá → báo lỗi (danh sách lỗi, chạy lại bằng tay).
//!   Lỗi của chính file PDF không đọc lại. Lần đọc hỏng đầu tiên không báo ra ngoài (không ghi dòng lỗi).
//! - Hết mô hình → dừng sớm; file chưa đọc giữ nguyên.
//! - 1 mô hình: chạy y như trước (`chay_hang`, dừng sau 3 lỗi mạng liên tiếp).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use super::anh::CauHinhAnh;
use super::chay::{chay_hang, doc_file, SuKien};
use super::loai_tai_lieu::LoaiTaiLieu;
use super::mo_hinh::{LoiDoc, MoHinhDoc};

/// 1 mô hình trong lần chạy.
pub struct ThanhVien {
    pub ten: String,
    pub mo_hinh: Box<dyn MoHinhDoc>,
    pub anh: CauHinhAnh,
    pub song_song: usize,
    pub trong_so: u32,
}

/// Mỗi file đọc tối đa bao nhiêu lần (kể cả lần ở mô hình khác).
const SO_LAN_TOI_DA: u32 = 2;
/// Lỗi mạng / quá tải / máy chủ lỗi bao nhiêu file liên tiếp thì loại mô hình.
const LOI_LIEN_TIEP_LOAI: u32 = 2;

/// Lỗi này nói gì về mô hình.
#[derive(Debug, PartialEq)]
enum KieuLoi {
    /// Không do mô hình (file hỏng / bấm Dừng): không đọc lại, không phạt mô hình.
    KhongDoLai,
    /// Mô hình trả lời được nhưng nội dung hỏng / không nhận ảnh: đọc lại ở mô hình khác, không phạt.
    NoiDung,
    /// Mô hình không dùng được nữa (sai khoá, model không còn).
    LoaiNgay,
    /// Mô hình tạm hỏng (mạng, quá tải, máy chủ lỗi): phạt, đủ số lần liên tiếp thì loại.
    TamHong,
}

fn kieu_loi(e: &LoiDoc) -> KieuLoi {
    match e {
        LoiDoc::File(_) | LoiDoc::DaDung => KieuLoi::KhongDoLai,
        LoiDoc::TraLoi(_) | LoiDoc::AnhKhongNhan(_) => KieuLoi::NoiDung,
        LoiDoc::Khoa(_) | LoiDoc::May(404, _) => KieuLoi::LoaiNgay,
        LoiDoc::Mang(_) | LoiDoc::QuaTai { .. } | LoiDoc::May(..) => KieuLoi::TamHong,
    }
}

/// 1 file trong hàng: (chỉ số, đường dẫn, số lần đã đọc).
type Viec = (usize, PathBuf, u32);

struct TrangThai {
    hang: Vec<VecDeque<Viec>>,
    con: Vec<bool>,
    loi_lien_tiep: Vec<u32>,
    /// Số file đang đọc (mọi mô hình): hàng rỗng mà còn file đang đọc thì chờ — file đó có thể quay lại hàng.
    dang_doc: usize,
    dung_som: bool,
    vong: VongChia,
}

/// Thứ tự chia theo vòng: [0 × w0, 1 × w1, …], con trỏ chạy vòng tròn, bỏ qua mô hình đã loại.
struct VongChia {
    mau: Vec<usize>,
    tro: usize,
}

impl VongChia {
    fn moi(trong_so: &[u32]) -> Self {
        let mau = trong_so.iter().enumerate().flat_map(|(i, w)| std::iter::repeat_n(i, (*w).max(1) as usize)).collect();
        Self { mau, tro: 0 }
    }

    /// Mô hình kế tiếp còn chạy, tránh `tranh` nếu còn mô hình khác.
    fn tiep(&mut self, con: &[bool], tranh: Option<usize>) -> Option<usize> {
        let ok = |i: usize, tranh: Option<usize>| con[i] && Some(i) != tranh;
        let tranh = tranh.filter(|t| con.iter().enumerate().any(|(i, c)| *c && i != *t));
        for _ in 0..self.mau.len() {
            let i = self.mau[self.tro % self.mau.len()];
            self.tro += 1;
            if ok(i, tranh) {
                return Some(i);
            }
        }
        None
    }
}

/// Chạy `files` trên các mô hình `tv`; chặn tới khi xong — gọi trong luồng nền. `dung` bật → không lấy file mới.
pub fn chay_nhom(files: &[(usize, PathBuf)], loai: &LoaiTaiLieu, tv: &[ThanhVien], dung: &AtomicBool, gui: &Sender<SuKien>) {
    if let [mot] = tv {
        return chay_hang(files, loai, &mot.anh, &*mot.mo_hinh, mot.song_song, dung, gui);
    }
    if tv.is_empty() {
        let _ = gui.send(SuKien::DungSom("Profile chưa có mô hình đọc nào đang bật".into()));
        let _ = gui.send(SuKien::HetHang);
        return;
    }
    let mut vong = VongChia::moi(&tv.iter().map(|t| t.trong_so).collect::<Vec<_>>());
    let con = vec![true; tv.len()];
    let mut hang = vec![VecDeque::new(); tv.len()];
    for (i, p) in files {
        if let Some(m) = vong.tiep(&con, None) {
            hang[m].push_back((*i, p.clone(), 0));
        }
    }
    let tt = Mutex::new(TrangThai { hang, con, loi_lien_tiep: vec![0; tv.len()], dang_doc: 0, dung_som: false, vong });
    let doi = Condvar::new();
    std::thread::scope(|s| {
        for (m, t) in tv.iter().enumerate() {
            for _ in 0..t.song_song.max(1) {
                let (tt, doi) = (&tt, &doi);
                s.spawn(move || luong(m, tv, loai, tt, doi, dung, gui));
            }
        }
    });
    let _ = gui.send(SuKien::HetHang);
}

fn luong(m: usize, tv: &[ThanhVien], loai: &LoaiTaiLieu, tt: &Mutex<TrangThai>, doi: &Condvar, dung: &AtomicBool, gui: &Sender<SuKien>) {
    let khoa = || tt.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        // Lấy file kế tiếp trong hàng của mô hình này
        let (i, pdf, lan) = {
            let mut g = khoa();
            loop {
                if dung.load(Ordering::Relaxed) || g.dung_som || !g.con[m] {
                    doi.notify_all();
                    return;
                }
                if let Some(v) = g.hang[m].pop_front() {
                    g.dang_doc += 1;
                    break v;
                }
                if g.dang_doc == 0 && g.hang.iter().all(VecDeque::is_empty) {
                    doi.notify_all();
                    return;
                }
                g = doi.wait_timeout(g, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        if lan == 0 {
            let _ = gui.send(SuKien::BatDau(i));
        }
        let kq = doc_file(&pdf, loai, &tv[m].anh, &*tv[m].mo_hinh, dung);
        let mut g = khoa();
        g.dang_doc -= 1;
        match kq {
            Ok(mut k) => {
                g.loi_lien_tiep[m] = 0;
                k.mo_hinh = tv[m].ten.clone();
                let _ = gui.send(SuKien::Xong(i, k));
            }
            Err(e) => {
                let kieu = kieu_loi(&e);
                match kieu {
                    KieuLoi::NoiDung => g.loi_lien_tiep[m] = 0,
                    KieuLoi::TamHong => g.loi_lien_tiep[m] += 1,
                    _ => {}
                }
                if g.con[m] && (kieu == KieuLoi::LoaiNgay || (kieu == KieuLoi::TamHong && g.loi_lien_tiep[m] >= LOI_LIEN_TIEP_LOAI)) {
                    loai_mo_hinh(&mut g, m, &format!("{}: {e}", tv[m].ten), gui);
                }
                let doc_lai = kieu != KieuLoi::KhongDoLai && lan + 1 < SO_LAN_TOI_DA;
                match doc_lai.then(|| { let con = g.con.clone(); g.vong.tiep(&con, Some(m)) }).flatten() {
                    Some(m2) => g.hang[m2].push_back((i, pdf, lan + 1)),
                    None => {
                        let _ = gui.send(SuKien::Loi(i, e.to_string()));
                    }
                }
            }
        }
        doi.notify_all();
    }
}

/// Loại mô hình `m`: chia lại file trong hàng của nó; không còn mô hình nào → dừng sớm.
fn loai_mo_hinh(g: &mut TrangThai, m: usize, ly_do: &str, gui: &Sender<SuKien>) {
    g.con[m] = false;
    let _ = gui.send(SuKien::LoaiMoHinh(ly_do.to_string()));
    let con_lai: Vec<Viec> = g.hang[m].drain(..).collect();
    if !g.con.iter().any(|c| *c) {
        g.dung_som = true;
        let _ = gui.send(SuKien::DungSom(format!("Mọi mô hình đọc đều lỗi (mô hình cuối — {ly_do}) — kiểm tra kết nối rồi Chạy lại")));
        return;
    }
    for v in con_lai {
        let con = g.con.clone();
        if let Some(m2) = g.vong.tiep(&con, None) {
            g.hang[m2].push_back(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chia_theo_vong_dung_trong_so() {
        let mut v = VongChia::moi(&[1, 2, 3]);
        let con = [true; 3];
        let mut dem = [0; 3];
        for _ in 0..12 {
            dem[v.tiep(&con, None).unwrap()] += 1;
        }
        assert_eq!(dem, [2, 4, 6]);
    }

    #[test]
    fn bo_qua_mo_hinh_da_loai_va_tranh_mo_hinh_vua_loi() {
        let mut v = VongChia::moi(&[1, 3]);
        assert_eq!(v.tiep(&[false, true], None), Some(1));
        assert_eq!(v.tiep(&[true, true], Some(1)), Some(0), "đọc lại ở mô hình khác");
        assert_eq!(v.tiep(&[false, true], Some(1)), Some(1), "chỉ còn 1 mô hình thì đọc lại ở chính nó");
        assert_eq!(v.tiep(&[false, false], None), None);
    }

    #[test]
    fn phan_loai_loi() {
        assert_eq!(kieu_loi(&LoiDoc::Khoa("401".into())), KieuLoi::LoaiNgay);
        assert_eq!(kieu_loi(&LoiDoc::May(404, String::new())), KieuLoi::LoaiNgay);
        assert_eq!(kieu_loi(&LoiDoc::May(500, String::new())), KieuLoi::TamHong);
        assert_eq!(kieu_loi(&LoiDoc::QuaTai { cho: None }), KieuLoi::TamHong);
        assert_eq!(kieu_loi(&LoiDoc::TraLoi(String::new())), KieuLoi::NoiDung);
        assert_eq!(kieu_loi(&LoiDoc::File(String::new())), KieuLoi::KhongDoLai);
        assert_eq!(kieu_loi(&LoiDoc::DaDung), KieuLoi::KhongDoLai);
    }
}
