//! Hàng đợi phân tích nền: nhiều luồng, mỗi luồng giữ phiên mô hình hướng trang + file PDF đang mở.
//! Trang đang hiện trên lưới được đưa lên trước; trang đã xoá khỏi lưới bị bỏ; huỷ bằng cờ dừng (< 1 s).

use crate::chung::pdf::anh::Anh;
use super::doc_chu::MoHinhChu;
use super::huong_trang::MoHinhHuong;
use super::phan_tich_trang::{phan_tich_trang, CauHinhPhanTich, KetQuaTrang};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// 1 trang cần phân tích: chỉ số file trong danh sách + số trang (1-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ViecTrang {
    pub file: usize,
    pub trang: usize,
}

pub enum SuKienPhanTich {
    #[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
    Trang { viec: ViecTrang, kq: KetQuaTrang, anh_nho: Option<Anh> },
    #[allow(dead_code)] // chưa dùng
    Loi { viec: ViecTrang, loi: String },
    /// Mọi luồng đã dừng (hết việc hoặc bị huỷ).
    Xong,
}

#[derive(Default)]
struct TrangThai {
    chinh: VecDeque<ViecTrang>,
    uu_tien: VecDeque<ViecTrang>,
    da_lay: HashSet<ViecTrang>,
    bo: HashSet<ViecTrang>,
}

pub struct HangDoi {
    tt: Mutex<TrangThai>,
    dung: AtomicBool,
}

impl HangDoi {
    pub fn moi(viec: impl IntoIterator<Item = ViecTrang>) -> Arc<Self> {
        Arc::new(Self { tt: Mutex::new(TrangThai { chinh: viec.into_iter().collect(), ..Default::default() }), dung: AtomicBool::new(false) })
    }

    /// Đưa các trang (đang hiện trên lưới) lên đầu hàng đợi; trang đã làm thì bỏ qua.
    #[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
    pub fn uu_tien(&self, ds: &[ViecTrang]) {
        let mut tt = self.tt.lock().unwrap();
        tt.uu_tien.clear();
        tt.uu_tien.extend(ds.iter().copied());
    }

    /// Bỏ trang khỏi hàng đợi (trang đã xoá khỏi lưới).
    pub fn bo(&self, v: ViecTrang) {
        self.tt.lock().unwrap().bo.insert(v);
    }

    pub fn dung(&self) {
        self.dung.store(true, Ordering::Relaxed);
    }

    pub fn da_dung(&self) -> bool {
        self.dung.load(Ordering::Relaxed)
    }

    fn lay(&self) -> Option<ViecTrang> {
        let mut tt = self.tt.lock().unwrap();
        loop {
            let v = match tt.uu_tien.pop_front() {
                Some(v) => v,
                None => tt.chinh.pop_front()?,
            };
            if !tt.bo.contains(&v) && tt.da_lay.insert(v) {
                return Some(v);
            }
        }
    }
}

/// Số luồng phân tích mặc định: số nhân CPU trừ 1 (chừa 1 cho giao diện), tối thiểu 1.
pub fn so_luong_mac_dinh() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).saturating_sub(1).max(1)
}

/// Chạy `so_luong` luồng phân tích; trả các handle để chờ (GUI không cần chờ — đọc sự kiện từ `gui`).
pub fn chay(hang: Arc<HangDoi>, pdf: Arc<Vec<PathBuf>>, ch: CauHinhPhanTich, so_luong: usize, gui: Sender<SuKienPhanTich>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let luong: Vec<_> = (0..so_luong.max(1))
            .map(|_| {
                let (hang, pdf, ch, gui) = (hang.clone(), pdf.clone(), ch.clone(), gui.clone());
                std::thread::spawn(move || lam_viec(&hang, &pdf, &ch, &gui))
            })
            .collect();
        for l in luong {
            let _ = l.join();
        }
        let _ = gui.send(SuKienPhanTich::Xong);
    })
}

fn lam_viec(hang: &HangDoi, pdf: &[PathBuf], ch: &CauHinhPhanTich, gui: &Sender<SuKienPhanTich>) {
    let mut mo_hinh = if ch.quet_xoay { MoHinhHuong::nap().ok() } else { None };
    let mut mo_hinh_chu = if ch.quet_chu { MoHinhChu::nap().ok() } else { None };
    // Giữ vài file đang mở: hàng đợi đi theo thứ tự file nên thường chỉ cần 1–2
    let mut dang_mo: HashMap<usize, mupdf::Document> = HashMap::new();
    while !hang.da_dung() {
        let Some(viec) = hang.lay() else { break };
        if !dang_mo.contains_key(&viec.file) {
            if dang_mo.len() >= 4 {
                dang_mo.clear();
            }
            match mupdf::Document::open(pdf[viec.file].to_string_lossy().as_ref()) {
                Ok(d) => {
                    dang_mo.insert(viec.file, d);
                }
                Err(e) => {
                    let _ = gui.send(SuKienPhanTich::Loi { viec, loi: format!("không mở được {}: {e}", pdf[viec.file].display()) });
                    continue;
                }
            }
        }
        let doc = &dang_mo[&viec.file];
        // Panic khi phân tích 1 trang chỉ thành lỗi của trang đó: không chặn, luồng chết làm mất trang và các trang
        // còn lại của luồng
        let kq = crate::chung::chan_panic::chay("phân tích trang", || {
            doc.load_page(viec.trang as i32 - 1).map_err(|e| e.to_string()).and_then(|t| {
                // Xin RAM theo cỡ ảnh render trước khi vẽ: trang khổ lớn (A1/A0) xếp hàng chờ thay vì cùng lúc làm tràn RAM
                let _phan = gioi_han_phan_tich().xin(t.bounds().map_or(0, |b| byte_render(b.x1 - b.x0, b.y1 - b.y0, ch.dpi)));
                phan_tich_trang(&t, ch, mo_hinh.as_mut(), mo_hinh_chu.as_mut())
            })
        });
        let su_kien = match kq {
            Ok((kq, anh_nho)) => SuKienPhanTich::Trang { viec, kq, anh_nho },
            Err(loi) => SuKienPhanTich::Loi { viec, loi },
        };
        if gui.send(su_kien).is_err() {
            break; // phía nhận đã đóng
        }
    }
}

/// Số bản ảnh cỡ trang giữ cùng lúc khi phân tích 1 trang (pixmap mupdf + bản RGB chép ra + bản xám / thu nhỏ).
const SO_BAN_ANH_PHAN_TICH: u64 = 3;

/// RAM ước tính để render + phân tích 1 trang `rong_pt × cao_pt` điểm PDF ở `dpi`.
fn byte_render(rong_pt: f32, cao_pt: f32, dpi: f32) -> u64 {
    let s = dpi.max(1.0) / 72.0;
    let px = (rong_pt.abs() * s).ceil() as u64 * (cao_pt.abs() * s).ceil() as u64;
    px.saturating_mul(3).saturating_mul(SO_BAN_ANH_PHAN_TICH)
}

/// Bộ đếm RAM riêng của Phân tích (ngân sách 1/3 RAM như Tách / Xóa ghim; mỗi luồng chỉ giữ 1 phần nên không khoá chéo).
fn gioi_han_phan_tich() -> &'static crate::chung::gioi_han::GioiHan {
    use crate::chung::gioi_han;
    static GH: std::sync::OnceLock<gioi_han::GioiHan> = std::sync::OnceLock::new();
    GH.get_or_init(|| gioi_han::GioiHan::moi(gioi_han::ngan_sach()))
}

/// Sắp lại kết quả về từ nhiều luồng theo đúng thứ tự hàng đợi (hồ sơ, trang): kết quả về sớm được giữ lại tới
/// lượt mới đưa ra, để giao diện cập nhật lần lượt từ trên xuống. Trang bị bỏ (xoá khỏi lưới) không chặn hàng.
pub struct XepThuTu<T> {
    thu_tu: Vec<ViecTrang>,
    ke: usize,
    cho: HashMap<ViecTrang, T>,
    bo: HashSet<ViecTrang>,
}

impl<T> XepThuTu<T> {
    pub fn moi(thu_tu: Vec<ViecTrang>) -> Self {
        Self { thu_tu, ke: 0, cho: HashMap::new(), bo: HashSet::new() }
    }

    /// Trang sẽ không có kết quả (bị bỏ khỏi hàng đợi).
    pub fn bo(&mut self, v: ViecTrang) {
        self.bo.insert(v);
    }

    /// Nhận 1 kết quả; trả các kết quả đã tới lượt, đúng thứ tự.
    pub fn nhan(&mut self, v: ViecTrang, x: T) -> Vec<(ViecTrang, T)> {
        self.cho.insert(v, x);
        let mut ra = Vec::new();
        while let Some(&v) = self.thu_tu.get(self.ke) {
            if let Some(x) = self.cho.remove(&v) {
                ra.push((v, x));
            } else if !self.bo.contains(&v) {
                break;
            }
            self.ke += 1;
        }
        ra
    }

    /// Kết thúc / dừng: trả mọi kết quả còn giữ, theo thứ tự.
    pub fn het(&mut self) -> Vec<(ViecTrang, T)> {
        let mut ra: Vec<_> = self.cho.drain().collect();
        ra.sort_by_key(|x| x.0);
        ra
    }
}

/// Danh sách việc cho cả thư mục: mọi trang của mọi file (theo thứ tự file, trang).
#[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
pub fn viec_ca_thu_muc(so_trang: &[usize]) -> Vec<ViecTrang> {
    so_trang.iter().enumerate().flat_map(|(file, &n)| (1..=n).map(move |trang| ViecTrang { file, trang })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::chi_so_trang::{phan_loai, LoaiTrang};

    #[test]
    fn byte_render_theo_kho_trang_va_dpi() {
        // A4 (595 × 842 pt) ở 150 dpi ≈ 1240 × 1755 px → ~19,6 MB cho 3 bản RGB
        let a4 = byte_render(595.0, 842.0, 150.0);
        assert!((19_000_000..20_500_000).contains(&a4), "{a4}");
        // A0 lớn gấp 16 lần A4; hạ xuống 72 dpi giảm ~4,3 lần
        assert!(byte_render(2384.0, 3370.0, 150.0) > a4 * 15);
        assert!(byte_render(595.0, 842.0, 72.0) * 4 < a4);
    }
    use std::sync::mpsc;

    fn v(file: usize, trang: usize) -> ViecTrang {
        ViecTrang { file, trang }
    }

    #[test]
    fn xep_thu_tu_dua_ra_lan_luot_trang_bo_khong_chan() {
        let mut x = XepThuTu::moi(vec![v(0, 1), v(0, 2), v(0, 3), v(1, 1)]);
        assert!(x.nhan(v(0, 2), 'b').is_empty(), "trang 2 về trước trang 1: giữ lại");
        assert!(x.nhan(v(1, 1), 'd').is_empty());
        assert_eq!(x.nhan(v(0, 1), 'a'), vec![(v(0, 1), 'a'), (v(0, 2), 'b')]);
        x.bo(v(0, 3));
        assert_eq!(x.nhan(v(1, 1), 'd'), vec![(v(1, 1), 'd')], "trang 3 bị bỏ không chặn hàng");
        assert!(x.nhan(v(5, 5), 'z').is_empty());
        assert_eq!(x.het(), vec![(v(5, 5), 'z')]);
    }

    #[test]
    fn uu_tien_truoc_bo_qua_trang_da_xoa_khong_lam_lai() {
        let h = HangDoi::moi((1..=10).map(|t| v(0, t)));
        assert_eq!(h.lay(), Some(v(0, 1)));
        h.uu_tien(&[v(0, 7), v(0, 1), v(0, 8)]);
        h.bo(v(0, 8));
        h.bo(v(0, 3));
        let mut con = Vec::new();
        while let Some(x) = h.lay() {
            con.push(x.trang);
        }
        assert_eq!(con, vec![7, 2, 4, 5, 6, 9, 10]);
    }

    fn chay_va_gom(pdf: Vec<PathBuf>, so_trang: &[usize], ch: CauHinhPhanTich, truoc: impl FnOnce(&HangDoi)) -> (Vec<(ViecTrang, KetQuaTrang)>, usize) {
        let hang = HangDoi::moi(viec_ca_thu_muc(so_trang));
        truoc(&hang);
        let (gui, nhan) = mpsc::channel();
        let h = chay(hang, Arc::new(pdf), ch, 3, gui);
        let (mut ds, mut loi) = (Vec::new(), 0);
        for sk in nhan {
            match sk {
                SuKienPhanTich::Trang { viec, kq, .. } => ds.push((viec, kq)),
                SuKienPhanTich::Loi { .. } => loi += 1,
                SuKienPhanTich::Xong => break,
            }
        }
        h.join().unwrap();
        ds.sort_by_key(|x| x.0);
        (ds, loi)
    }

    #[test]
    fn phan_tich_moi_trang_dung_1_lan_va_file_loi_khong_chan() {
        let thu_muc = std::env::temp_dir().join(format!("dema4_hang_doi_{}", std::process::id()));
        std::fs::create_dir_all(&thu_muc).unwrap();
        let a = thu_muc.join("a.pdf");
        crate::chung::thu_nghiem::tao_pdf(&a, 5);
        let hong = thu_muc.join("hong.pdf");
        std::fs::write(&hong, b"khong phai pdf").unwrap();
        let (ds, loi) = chay_va_gom(vec![a, hong], &[5, 2], CauHinhPhanTich::default(), |h| h.bo(v(0, 4)));
        assert_eq!(ds.iter().map(|x| x.0.trang).collect::<Vec<_>>(), vec![1, 2, 3, 5]);
        assert_eq!(loi, 2, "file hỏng báo lỗi từng trang, không làm dừng file khác");
        // Trang chỉ có 1 dòng chữ nhỏ "Trang n": đủ trắng → loại Trắng, đã quét mã, có chỉ số, không chạy mô hình hướng
        let ch = CauHinhPhanTich::default();
        assert!(
            ds.iter().all(|x| x.1.loai_quet.is_some() && x.1.huong.is_none() && x.1.chi_so.is_some_and(|cs| phan_loai(cs, ch.nguong_trang, ch.nguong_nghi) == LoaiTrang::Trang)),
            "{:?}",
            ds.iter().map(|x| x.1.chi_so).collect::<Vec<_>>()
        );
        // Tắt cả 3 loại quét → không render, kết quả rỗng
        let (ds, _) = chay_va_gom(vec![thu_muc.join("a.pdf")], &[5], CauHinhPhanTich { quet_trang: false, quet_ma: false, quet_xoay: false, ..Default::default() }, |_| {});
        assert!(ds.iter().all(|x| x.1 == KetQuaTrang::default()));
        let _ = std::fs::remove_dir_all(&thu_muc);
    }

    #[test]
    fn huy_dung_nhanh_khong_panic() {
        let hang = HangDoi::moi((0..100_000).map(|t| v(0, t + 1)));
        hang.dung();
        let (gui, nhan) = mpsc::channel();
        let t0 = std::time::Instant::now();
        chay(hang, Arc::new(vec![PathBuf::from("/khong/co.pdf")]), CauHinhPhanTich::default(), 4, gui).join().unwrap();
        assert!(matches!(nhan.recv().unwrap(), SuKienPhanTich::Xong));
        assert!(t0.elapsed().as_secs_f64() < 1.0);
    }
}
